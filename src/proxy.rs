//! The local proxy for players that can't send the Referer header the video
//! CDN requires (VLC on iPad/iPhone and Android).
//!
//! A small HTTP server on 127.0.0.1 serves a rewritten playlist whose segments
//! point back at it. Background workers download the segments (with the
//! Referer) into memory, a little ahead of the segment VLC asked for last, and
//! follow VLC when it seeks. A segment that isn't there yet is waited for,
//! never answered with 404: VLC treats a 404 as the end of the video.

use crate::http::Client;
use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Segments kept buffered ahead of VLC (a few seconds each).
fn ahead() -> usize {
    std::env::var("MAKU_AHEAD").ok().and_then(|v| v.parse().ok()).unwrap_or(20)
}

/// Segments downloaded at the same time.
fn workers() -> usize {
    std::env::var("MAKU_PARALLEL").ok().and_then(|v| v.parse().ok()).filter(|&n| n >= 1).unwrap_or(2)
}

struct Episode {
    id: u64,
    playlist: String,
    sub: Option<Vec<u8>>,
    urls: Vec<String>,
    referer: String,
    segs: HashMap<usize, Arc<Vec<u8>>>,
    /// Segment VLC asked for last (1-based); 0 before it asked.
    pos: usize,
    inflight: HashSet<usize>,
    tries: HashMap<usize, u32>,
    /// Segments that failed 3 times: answered with 404 so VLC skips them.
    skipped: HashSet<usize>,
    last_error: Option<String>,
}

#[derive(Default)]
struct State {
    ep: Option<Episode>,
}

struct Shared {
    st: Mutex<State>,
    cv: Condvar,
    log: Mutex<Option<std::fs::File>>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn log(&self, msg: &str) {
        if let Some(f) = self.log.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = writeln!(f, "{} {msg}", clock());
        }
    }
}

fn clock() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) % 86400;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

pub struct Proxy {
    pub port: u16,
    shared: Arc<Shared>,
    next_id: u64,
}

impl Proxy {
    /// Start the server on `port` (or the next free one of the 10 after it).
    pub fn start(port: u16, log_path: Option<std::path::PathBuf>) -> io::Result<Proxy> {
        let mut bound = None;
        for p in port..port.saturating_add(10) {
            match TcpListener::bind(("127.0.0.1", p)) {
                Ok(l) => {
                    bound = Some((l, p));
                    break;
                }
                Err(e) if e.kind() == io::ErrorKind::AddrInUse => continue,
                Err(e) => return Err(e),
            }
        }
        let (listener, port) = bound.ok_or_else(|| io::Error::new(io::ErrorKind::AddrInUse, format!("ports {port}-{} are in use", port + 9)))?;
        let log = log_path.and_then(|p| {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            std::fs::File::create(p).ok()
        });
        let shared = Arc::new(Shared { st: Mutex::new(State::default()), cv: Condvar::new(), log: Mutex::new(log) });
        let sh = shared.clone();
        std::thread::spawn(move || {
            for conn in listener.incoming().flatten() {
                let sh = sh.clone();
                std::thread::spawn(move || {
                    let _ = serve(&sh, conn);
                });
            }
        });
        Ok(Proxy { port, shared, next_id: now_id() })
    }

    pub fn base(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// The prefix that segment URLs in the playlist for episode `id` start with.
    pub fn segment_prefix(&self, id: u64) -> String {
        format!("{}/{id}/", self.base())
    }

    /// A new episode id (call before rewriting its playlist).
    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Serve this episode from now on and start downloading it; the previous
    /// episode's downloads stop.
    pub fn play(&self, id: u64, playlist: String, urls: Vec<String>, referer: String, sub: Option<Vec<u8>>) {
        {
            let mut st = self.shared.lock();
            st.ep = Some(Episode {
                id,
                playlist,
                sub,
                urls,
                referer,
                segs: HashMap::new(),
                pos: 0,
                inflight: HashSet::new(),
                tries: HashMap::new(),
                skipped: HashSet::new(),
                last_error: None,
            });
        }
        self.shared.cv.notify_all();
        self.shared.log(&format!("episode {id}: start"));
        for _ in 0..workers() {
            let sh = self.shared.clone();
            std::thread::spawn(move || worker(&sh, id));
        }
    }

    /// Stop serving and downloading the current episode.
    pub fn stop(&self) {
        self.shared.lock().ep = None;
        self.shared.cv.notify_all();
    }

    /// Wait until the first `need` segments are downloaded.
    pub fn wait_ready(&self, id: u64, need: usize, timeout: Duration) -> Result<(), String> {
        let t = Instant::now();
        let mut st = self.shared.lock();
        loop {
            let Some(ep) = st.ep.as_ref().filter(|e| e.id == id) else { return Err("stopped".into()) };
            let need = need.min(ep.urls.len());
            if (1..=need).all(|k| ep.segs.contains_key(&k)) {
                return Ok(());
            }
            if ep.skipped.contains(&1) || t.elapsed() >= timeout {
                return Err(ep.last_error.clone().unwrap_or_else(|| "timed out".into()));
            }
            st = self.shared.cv.wait_timeout(st, Duration::from_millis(500)).map(|r| r.0).unwrap_or_else(|e| e.into_inner().0);
        }
    }
}

fn now_id() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(1) * 100
}

/// Download segments of episode `id` ahead of VLC until the episode changes.
fn worker(sh: &Shared, id: u64) {
    let mut client = Client::new();
    let mut backoff = Duration::from_secs(15);
    loop {
        let (n, url, referer) = {
            let mut st = sh.lock();
            loop {
                let Some(ep) = st.ep.as_mut().filter(|e| e.id == id) else { return };
                let pos = ep.pos.max(1);
                // forget segments well behind the viewer
                ep.segs.retain(|&k, _| k + 2 >= pos);
                let end = (pos + ahead()).min(ep.urls.len());
                let next = (pos..=end).find(|k| !ep.segs.contains_key(k) && !ep.inflight.contains(k) && !ep.skipped.contains(k));
                if let Some(k) = next {
                    ep.inflight.insert(k);
                    break (k, ep.urls[k - 1].clone(), ep.referer.clone());
                }
                st = sh.cv.wait_timeout(st, Duration::from_secs(1)).map(|r| r.0).unwrap_or_else(|e| e.into_inner().0);
            }
        };
        let t = Instant::now();
        let result = client.get(&url, &[("Referer", &referer)]);
        let mut wait = None;
        {
            let mut st = sh.lock();
            let Some(ep) = st.ep.as_mut().filter(|e| e.id == id) else { return };
            ep.inflight.remove(&n);
            let err = match result {
                Ok(r) if r.ok() && !r.body.is_empty() => {
                    sh.log(&format!("seg {n} buffered {} bytes in {} ms", r.body.len(), t.elapsed().as_millis()));
                    ep.segs.insert(n, Arc::new(r.body));
                    ep.tries.remove(&n);
                    backoff = Duration::from_secs(15);
                    None
                }
                Ok(r) if r.status == 429 => {
                    // the CDN asks to slow down: wait, longer each time
                    wait = Some(backoff);
                    backoff = (backoff * 2).min(Duration::from_secs(120));
                    Some("HTTP 429 (the video server asks to slow down)".to_string())
                }
                Ok(r) => Some(format!("HTTP {}", r.status)),
                Err(e) => Some(e.to_string()),
            };
            if let Some(e) = err {
                sh.log(&format!("seg {n} FAILED: {e}"));
                if wait.is_none() {
                    let tries = ep.tries.entry(n).or_insert(0);
                    *tries += 1;
                    if *tries >= 3 {
                        ep.skipped.insert(n);
                        sh.log(&format!("seg {n} skipped after 3 tries"));
                    }
                    wait = Some(Duration::from_secs(2));
                }
                ep.last_error = Some(e);
            }
        }
        sh.cv.notify_all();
        if let Some(w) = wait {
            crate::ui::sleep(w);
        }
    }
}

/// Answer one HTTP request from the player.
fn serve(sh: &Shared, mut conn: TcpStream) -> io::Result<()> {
    let mut r = BufReader::new(conn.try_clone()?);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let path = line.split_whitespace().nth(1).unwrap_or("/").split('?').next().unwrap_or("/").to_string();
    let mut range_start: Option<usize> = None;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("range") {
                range_start = v.trim().strip_prefix("bytes=").and_then(|v| v.split('-').next()?.parse().ok());
            }
        }
    }
    sh.log(&format!("url:{path}"));

    let found: Option<(&str, Arc<Vec<u8>>)> = if path == "/maku.txt" {
        Some(("text/plain", Arc::new(b"maku\n".to_vec())))
    } else if let Some(id) = path.strip_prefix('/').and_then(|p| p.strip_suffix("m.m3u8")).and_then(|p| p.parse::<u64>().ok()) {
        // Android: a master playlist that carries the subtitles as a track,
        // since video apps there can't be handed a subtitle file
        let st = sh.lock();
        st.ep.as_ref().filter(|e| e.id == id).map(|e| ("application/vnd.apple.mpegurl", Arc::new(master_playlist(id, e.sub.is_some()).into_bytes())))
    } else if let Some(id) = path.strip_prefix('/').and_then(|p| p.strip_suffix("s.m3u8")).and_then(|p| p.parse::<u64>().ok()) {
        let st = sh.lock();
        st.ep.as_ref().filter(|e| e.id == id && e.sub.is_some()).map(|e| ("application/vnd.apple.mpegurl", Arc::new(sub_playlist(id, &e.playlist).into_bytes())))
    } else if let Some(id) = path.strip_prefix('/').and_then(|p| p.strip_suffix(".m3u8")).and_then(|p| p.parse::<u64>().ok()) {
        let st = sh.lock();
        st.ep.as_ref().filter(|e| e.id == id).map(|e| ("application/vnd.apple.mpegurl", Arc::new(e.playlist.clone().into_bytes())))
    } else if let Some(id) = path.strip_prefix('/').and_then(|p| p.strip_suffix(".vtt")).and_then(|p| p.parse::<u64>().ok()) {
        let st = sh.lock();
        st.ep.as_ref().filter(|e| e.id == id).and_then(|e| e.sub.clone()).map(|s| ("text/vtt", Arc::new(s)))
    } else if let Some((id, n)) = segment_path(&path) {
        wait_segment(sh, id, n).map(|s| ("video/mp2t", s))
    } else {
        None
    };

    let Some((ctype, data)) = found else {
        sh.log(&format!("response:404 {path}"));
        return conn.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    };
    let len = data.len();
    match range_start.filter(|&s| s > 0 && s < len) {
        Some(s) => {
            write!(
                conn,
                "HTTP/1.1 206 Partial Content\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nContent-Range: bytes {s}-{}/{len}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                len - s,
                len - 1
            )?;
            conn.write_all(&data[s..])?;
        }
        None => {
            write!(conn, "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {len}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n")?;
            conn.write_all(&data)?;
        }
    }
    conn.flush()
}

/// "/<id>/<n>.ts" -> (id, n)
/// `{id}m.m3u8`: the episode as one variant plus, when there are
/// subtitles, a WebVTT subtitle track (`{id}s.m3u8`).
fn master_playlist(id: u64, sub: bool) -> String {
    let mut m = String::from("#EXTM3U\n#EXT-X-VERSION:3\n");
    if sub {
        m.push_str(&format!("#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID=\"subs\",NAME=\"Subtitles\",LANGUAGE=\"en\",DEFAULT=YES,AUTOSELECT=YES,FORCED=NO,URI=\"{id}s.m3u8\"\n"));
        m.push_str("#EXT-X-STREAM-INF:BANDWIDTH=2000000,SUBTITLES=\"subs\"\n");
    } else {
        m.push_str("#EXT-X-STREAM-INF:BANDWIDTH=2000000\n");
    }
    m.push_str(&format!("{id}.m3u8\n"));
    m
}

/// `{id}s.m3u8`: the whole subtitle file as one segment as long as the episode.
fn sub_playlist(id: u64, media: &str) -> String {
    let total: f64 = media.lines().filter_map(|l| l.strip_prefix("#EXTINF:")?.split(',').next()?.trim().parse::<f64>().ok()).sum();
    let total = total.max(1.0);
    format!(
        "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:{}\n#EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXTINF:{total:.3},\n{id}.vtt\n#EXT-X-ENDLIST\n",
        total.ceil() as u64
    )
}

fn segment_path(path: &str) -> Option<(u64, usize)> {
    let (id, file) = path.strip_prefix('/')?.split_once('/')?;
    Some((id.parse().ok()?, file.strip_suffix(".ts")?.parse().ok()?))
}

/// VLC asked for segment n: remember the position and wait (up to 10 minutes,
/// while the episode is current) until the segment is downloaded.
fn wait_segment(sh: &Shared, id: u64, n: usize) -> Option<Arc<Vec<u8>>> {
    let t = Instant::now();
    let mut st = sh.lock();
    if let Some(ep) = st.ep.as_mut().filter(|e| e.id == id) {
        if n != ep.pos {
            if ep.pos != 0 && (n > ep.pos + 1 || n < ep.pos) {
                sh.log(&format!("VLC moved to seg {n}"));
            }
            ep.pos = n;
            sh.cv.notify_all();
        }
    }
    loop {
        let ep = st.ep.as_ref().filter(|e| e.id == id)?;
        if n == 0 || n > ep.urls.len() || ep.skipped.contains(&n) {
            return None;
        }
        if let Some(s) = ep.segs.get(&n) {
            return Some(s.clone());
        }
        if t.elapsed() > Duration::from_secs(600) {
            return None;
        }
        st = sh.cv.wait_timeout(st, Duration::from_millis(500)).map(|r| r.0).unwrap_or_else(|e| e.into_inner().0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_paths() {
        assert_eq!(segment_path("/123/4.ts"), Some((123, 4)));
        assert_eq!(segment_path("/123.m3u8"), None);
        assert_eq!(segment_path("/x/4.ts"), None);
    }
}
