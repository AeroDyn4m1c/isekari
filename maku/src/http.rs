//! A small HTTP/1.1 client: HTTPS through rustls with the plain-Rust crypto
//! provider, connections kept open and reused per host (every TLS handshake
//! is slow on iSH), redirects, chunked bodies.
//!
//! Timeouts: iSH rejects SO_RCVTIMEO/SO_SNDTIMEO (EINVAL), so on Unix the
//! socket is non-blocking and every read/write waits with poll() instead.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

pub const AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36";

/// How long a connection may stay silent before the request fails.
const STALL: Duration = Duration::from_secs(20);
const CONNECT: Duration = Duration::from_secs(15);

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

struct Url {
    https: bool,
    host: String,
    port: u16,
    path: String,
}

fn parse_url(url: &str) -> io::Result<Url> {
    let bad = || io::Error::new(io::ErrorKind::InvalidInput, format!("bad URL: {url}"));
    let (https, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(bad());
    };
    let (hostport, path) = match rest.find(['/', '?']) {
        Some(i) if rest.as_bytes()[i] == b'/' => (&rest[..i], rest[i..].to_string()),
        Some(i) => (&rest[..i], format!("/{}", &rest[i..])),
        None => (rest, "/".to_string()),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => (h.to_string(), p.parse().map_err(|_| bad())?),
        _ => (hostport.to_string(), if https { 443 } else { 80 }),
    };
    if host.is_empty() {
        return Err(bad());
    }
    Ok(Url { https, host, port, path })
}

/// Resolve a (possibly relative) URL against a base URL.
pub fn join(base: &str, uri: &str) -> String {
    if uri.starts_with("http://") || uri.starts_with("https://") {
        return uri.to_string();
    }
    let scheme_end = base.find("://").map(|i| i + 3).unwrap_or(0);
    if let Some(stripped) = uri.strip_prefix("//") {
        return format!("{}{}", &base[..scheme_end], stripped);
    }
    let origin_end = base[scheme_end..].find('/').map(|i| scheme_end + i).unwrap_or(base.len());
    if uri.starts_with('/') {
        return format!("{}{}", &base[..origin_end], uri);
    }
    let no_query = base.split(['?', '#']).next().unwrap_or(base);
    let dir_end = no_query.rfind('/').filter(|&i| i >= origin_end).unwrap_or(no_query.len());
    format!("{}/{}", &no_query[..dir_end], uri)
}

// ---------- sockets with timeouts that work on iSH ----------

struct Sock(TcpStream);

impl Sock {
    fn connect(host: &str, port: u16) -> io::Result<Sock> {
        let mut last = io::Error::new(io::ErrorKind::NotFound, format!("no address for {host}"));
        for addr in (host, port).to_socket_addrs()? {
            match TcpStream::connect_timeout(&addr, CONNECT) {
                Ok(s) => {
                    let _ = s.set_nodelay(true);
                    #[cfg(unix)]
                    s.set_nonblocking(true)?;
                    #[cfg(not(unix))]
                    {
                        s.set_read_timeout(Some(STALL))?;
                        s.set_write_timeout(Some(STALL))?;
                    }
                    return Ok(Sock(s));
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    #[cfg(unix)]
    fn wait(&self, events: libc::c_short) -> io::Result<()> {
        use std::os::fd::AsRawFd;
        let mut p = libc::pollfd { fd: self.0.as_raw_fd(), events, revents: 0 };
        loop {
            let r = unsafe { libc::poll(&mut p, 1, STALL.as_millis() as libc::c_int) };
            if r > 0 {
                return Ok(());
            }
            if r == 0 {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "the server stopped responding"));
            }
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
    }
}

impl Read for Sock {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            match self.0.read(buf) {
                #[cfg(unix)]
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => self.wait(libc::POLLIN)?,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                r => return r,
            }
        }
    }
}

impl Write for Sock {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        loop {
            match self.0.write(buf) {
                #[cfg(unix)]
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => self.wait(libc::POLLOUT)?,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                r => return r,
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

// ---------- TLS ----------

fn tls_config() -> Arc<rustls::ClientConfig> {
    static CONFIG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let mut provider = rustls_rustcrypto::provider();
            // ChaCha20 first: much faster than AES without AES hardware (iSH)
            provider.cipher_suites.sort_by_key(|s| !format!("{:?}", s.suite()).contains("CHACHA20"));
            let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            Arc::new(
                rustls::ClientConfig::builder_with_provider(Arc::new(provider))
                    .with_safe_default_protocol_versions()
                    .expect("TLS versions")
                    .with_root_certificates(roots)
                    .with_no_client_auth(),
            )
        })
        .clone()
}

trait Stream: Read + Write + Send {}
impl<T: Read + Write + Send> Stream for T {}

struct Conn {
    io: BufReader<Box<dyn Stream>>,
}

impl Conn {
    fn open(u: &Url) -> io::Result<Conn> {
        let sock = Sock::connect(&u.host, u.port)?;
        let stream: Box<dyn Stream> = if u.https {
            let name = rustls::pki_types::ServerName::try_from(u.host.clone())
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
            let conn = rustls::ClientConnection::new(tls_config(), name).map_err(io::Error::other)?;
            Box::new(rustls::StreamOwned::new(conn, sock))
        } else {
            Box::new(sock)
        };
        Ok(Conn { io: BufReader::with_capacity(64 * 1024, stream) })
    }
}

// ---------- client ----------

/// One client per thread: it keeps a connection open per host.
pub struct Client {
    conns: HashMap<(bool, String, u16), Conn>,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    pub fn new() -> Client {
        Client { conns: HashMap::new() }
    }

    pub fn get(&mut self, url: &str, headers: &[(&str, &str)]) -> io::Result<Response> {
        self.request("GET", url, headers, None)
    }

    pub fn post(&mut self, url: &str, headers: &[(&str, &str)], body: &[u8]) -> io::Result<Response> {
        self.request("POST", url, headers, Some(body))
    }

    /// Like get, but an HTTP error status becomes an error.
    pub fn get_ok(&mut self, url: &str, headers: &[(&str, &str)]) -> io::Result<Response> {
        let r = self.get(url, headers)?;
        if r.ok() {
            Ok(r)
        } else {
            Err(io::Error::other(format!("HTTP {}", r.status)))
        }
    }

    pub fn request(&mut self, method: &str, url: &str, headers: &[(&str, &str)], body: Option<&[u8]>) -> io::Result<Response> {
        let mut url = url.to_string();
        let mut method = method.to_string();
        let mut body = body;
        for _ in 0..6 {
            let r = self.once(&method, &url, headers, body)?;
            if matches!(r.status, 301 | 302 | 303 | 307 | 308) {
                if let Some(loc) = r.header("location") {
                    url = join(&url, loc);
                    if r.status == 303 || (method == "POST" && matches!(r.status, 301 | 302)) {
                        method = "GET".into();
                        body = None;
                    }
                    continue;
                }
            }
            return Ok(r);
        }
        Err(io::Error::other("too many redirects"))
    }

    fn once(&mut self, method: &str, url: &str, headers: &[(&str, &str)], body: Option<&[u8]>) -> io::Result<Response> {
        let u = parse_url(url)?;
        let key = (u.https, u.host.clone(), u.port);
        let mut req = format!("{method} {} HTTP/1.1\r\nHost: {}\r\n", u.path, u.host);
        let mut has_agent = false;
        for (k, v) in headers {
            has_agent |= k.eq_ignore_ascii_case("user-agent");
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        if !has_agent {
            req.push_str(&format!("User-Agent: {AGENT}\r\n"));
        }
        if let Some(b) = body {
            req.push_str(&format!("Content-Length: {}\r\n", b.len()));
        }
        req.push_str("Accept-Encoding: identity\r\nConnection: keep-alive\r\n\r\n");

        // a kept connection may have been closed by the server: then try once on a new one
        for attempt in 0..2 {
            let reused = self.conns.contains_key(&key);
            let mut conn = match self.conns.remove(&key) {
                Some(c) => c,
                None => Conn::open(&u)?,
            };
            match exchange(&mut conn, &req, body, method == "HEAD") {
                Ok((resp, keep)) => {
                    if keep {
                        self.conns.insert(key, conn);
                    }
                    return Ok(resp);
                }
                Err(e) if reused && attempt == 0 && e.kind() != io::ErrorKind::TimedOut => continue,
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    }
}

fn exchange(conn: &mut Conn, req: &str, body: Option<&[u8]>, head: bool) -> io::Result<(Response, bool)> {
    let w = conn.io.get_mut();
    w.write_all(req.as_bytes())?;
    if let Some(b) = body {
        w.write_all(b)?;
    }
    w.flush()?;

    let r = &mut conn.io;
    let mut line = String::new();
    if r.read_line(&mut line)? == 0 {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "connection closed"));
    }
    let mut parts = line.split_whitespace();
    let version = parts.next().unwrap_or("").to_string();
    let status: u16 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(|| io::Error::other(format!("bad HTTP reply: {}", line.trim())))?;
    let mut headers = Vec::new();
    loop {
        line.clear();
        if r.read_line(&mut line)? == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "connection closed in headers"));
        }
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let get = |n: &str| headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| v.to_ascii_lowercase());
    let mut keep = version == "HTTP/1.1" && get("connection").as_deref() != Some("close");
    let mut out = Vec::new();
    if head || status == 204 || status == 304 || (100..200).contains(&status) {
    } else if get("transfer-encoding").is_some_and(|t| t.contains("chunked")) {
        loop {
            line.clear();
            r.read_line(&mut line)?;
            let size = usize::from_str_radix(line.trim().split(';').next().unwrap_or(""), 16)
                .map_err(|_| io::Error::other("bad chunk size"))?;
            if size == 0 {
                // trailers until an empty line
                loop {
                    line.clear();
                    if r.read_line(&mut line)? == 0 || line.trim().is_empty() {
                        break;
                    }
                }
                break;
            }
            let start = out.len();
            out.resize(start + size, 0);
            r.read_exact(&mut out[start..])?;
            line.clear();
            r.read_line(&mut line)?;
        }
    } else if let Some(len) = get("content-length").and_then(|l| l.parse::<usize>().ok()) {
        out.resize(len, 0);
        r.read_exact(&mut out)?;
    } else {
        // no length: the body ends when the server closes
        match r.read_to_end(&mut out) {
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof && !out.is_empty() => {}
            Err(e) => return Err(e),
        }
        keep = false;
    }
    Ok((Response { status, headers, body: out }, keep))
}

/// Percent-encode everything except unreserved characters (like jq's @uri).
pub fn uri_encode(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins() {
        let b = "https://cdn.example/a/b/master.m3u8?token=x";
        assert_eq!(join(b, "720/index.m3u8"), "https://cdn.example/a/b/720/index.m3u8");
        assert_eq!(join(b, "/x/y.ts"), "https://cdn.example/x/y.ts");
        assert_eq!(join(b, "https://o/z.ts"), "https://o/z.ts");
        assert_eq!(join("https://h", "a.ts"), "https://h/a.ts");
    }

    #[test]
    fn urls() {
        let u = parse_url("https://graphql.anilist.co").unwrap();
        assert_eq!((u.https, u.host.as_str(), u.port, u.path.as_str()), (true, "graphql.anilist.co", 443, "/"));
        let u = parse_url("http://127.0.0.1:8642/1.m3u8?x=1").unwrap();
        assert_eq!((u.https, u.port, u.path.as_str()), (false, 8642, "/1.m3u8?x=1"));
        let u = parse_url("https://h.example?q=1").unwrap();
        assert_eq!(u.path, "/?q=1");
    }
}
