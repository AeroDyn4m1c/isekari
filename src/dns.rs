//! Name lookup for the Android build. maku is a static Linux (musl) program,
//! and musl reads the DNS servers from /etc/resolv.conf, which Android doesn't
//! have: every lookup would fail. When that file is missing, maku asks the
//! servers from Termux's resolv.conf (then 1.1.1.1 and 8.8.8.8) itself, with
//! one small UDP query for the IPv4 address. Elsewhere the system lookup is
//! used. `MAKU_OWN_DNS=1` forces this path (for testing on Linux).

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::Mutex;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(3);

static CACHE: Mutex<Option<HashMap<String, Vec<IpAddr>>>> = Mutex::new(None);

pub fn lookup(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    if !own_dns() || host == "localhost" {
        return Ok((host, port).to_socket_addrs()?.collect());
    }
    if let Some(ips) = CACHE.lock().unwrap().as_ref().and_then(|c| c.get(host).cloned()) {
        return Ok(ips.into_iter().map(|ip| SocketAddr::new(ip, port)).collect());
    }
    let mut last = io::Error::new(io::ErrorKind::NotFound, format!("no address for {host}"));
    for server in servers() {
        match query(server, host) {
            Ok(ips) if !ips.is_empty() => {
                CACHE.lock().unwrap().get_or_insert_with(HashMap::new).insert(host.to_string(), ips.clone());
                return Ok(ips.into_iter().map(|ip| SocketAddr::new(ip, port)).collect());
            }
            Ok(_) => {}
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn own_dns() -> bool {
    std::env::var("MAKU_OWN_DNS").is_ok_and(|v| v == "1")
        || (cfg!(target_os = "linux") && !std::path::Path::new("/etc/resolv.conf").exists())
}

/// Termux's DNS servers, then two public ones.
fn servers() -> Vec<IpAddr> {
    let prefix = std::env::var("PREFIX").unwrap_or_else(|_| "/data/data/com.termux/files/usr".into());
    let mut v: Vec<IpAddr> = std::fs::read_to_string(format!("{prefix}/etc/resolv.conf"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim().strip_prefix("nameserver")?.trim().parse().ok())
        .collect();
    for s in [Ipv4Addr::new(1, 1, 1, 1), Ipv4Addr::new(8, 8, 8, 8)] {
        if !v.contains(&IpAddr::V4(s)) {
            v.push(IpAddr::V4(s));
        }
    }
    v
}

fn query(server: IpAddr, host: &str) -> io::Result<Vec<IpAddr>> {
    let bind: SocketAddr = if server.is_ipv4() { "0.0.0.0:0".parse().unwrap() } else { "[::]:0".parse().unwrap() };
    let sock = UdpSocket::bind(bind)?;
    sock.connect(SocketAddr::new(server, 53))?;
    sock.set_read_timeout(Some(WAIT))?;
    let id = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().subsec_nanos() & 0xffff) as u16;
    let q = build_query(id, host)?;
    let mut buf = [0u8; 1500];
    for _ in 0..2 {
        sock.send(&q)?;
        match sock.recv(&mut buf) {
            Ok(n) => return parse_answer(&buf[..n], id),
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::TimedOut, format!("DNS server {server} did not answer")))
}

fn build_query(id: u16, host: &str) -> io::Result<Vec<u8>> {
    let mut q = Vec::with_capacity(32 + host.len());
    q.extend_from_slice(&id.to_be_bytes());
    q.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]); // recursion desired, 1 question
    for label in host.trim_end_matches('.').split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("bad host name {host}")));
        }
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.extend_from_slice(&[0, 0, 1, 0, 1]); // end, type A, class IN
    Ok(q)
}

/// Skip a (possibly compressed) name, return the position after it.
fn skip_name(m: &[u8], mut i: usize) -> Option<usize> {
    loop {
        let b = *m.get(i)?;
        if b == 0 {
            return Some(i + 1);
        }
        if b & 0xC0 == 0xC0 {
            return Some(i + 2);
        }
        i += 1 + b as usize;
    }
}

fn parse_answer(m: &[u8], id: u16) -> io::Result<Vec<IpAddr>> {
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "bad DNS answer");
    if m.len() < 12 || u16::from_be_bytes([m[0], m[1]]) != id {
        return Err(bad());
    }
    if m[3] & 0x0F == 3 {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no such host"));
    }
    let qd = u16::from_be_bytes([m[4], m[5]]);
    let an = u16::from_be_bytes([m[6], m[7]]);
    let mut i = 12;
    for _ in 0..qd {
        i = skip_name(m, i).ok_or_else(bad)? + 4;
    }
    let mut ips = Vec::new();
    for _ in 0..an {
        i = skip_name(m, i).ok_or_else(bad)?;
        let h = m.get(i..i + 10).ok_or_else(bad)?;
        let (typ, len) = (u16::from_be_bytes([h[0], h[1]]), u16::from_be_bytes([h[8], h[9]]) as usize);
        let data = m.get(i + 10..i + 10 + len).ok_or_else(bad)?;
        if typ == 1 && len == 4 {
            ips.push(IpAddr::V4(Ipv4Addr::new(data[0], data[1], data[2], data[3])));
        }
        i += 10 + len;
    }
    Ok(ips)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answer_with_cname() {
        // question a.io; answers: a.io CNAME b.io (compressed), b.io A 1.2.3.4
        let mut m = vec![0x12, 0x34, 0x81, 0x80, 0, 1, 0, 2, 0, 0, 0, 0];
        m.extend_from_slice(&[1, b'a', 2, b'i', b'o', 0, 0, 1, 0, 1]);
        m.extend_from_slice(&[0xC0, 12, 0, 5, 0, 1, 0, 0, 0, 60, 0, 4, 1, b'b', 0xC0, 14]);
        m.extend_from_slice(&[0xC0, 34, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 1, 2, 3, 4]);
        assert_eq!(parse_answer(&m, 0x1234).unwrap(), vec![IpAddr::V4(Ipv4Addr::new(1, 2, 3, 4))]);
        assert!(parse_answer(&m, 0x9999).is_err());
        assert_eq!(build_query(1, "a.io").unwrap().len(), 12 + 6 + 4);
    }
}
