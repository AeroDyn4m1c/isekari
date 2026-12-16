//! Downloads (`maku -D`). Episodes are saved as
//! "<title> - Episode NN (sub|dub).mkv" with the subtitles inside (through
//! ffmpeg), or as .ts plus .vtt when ffmpeg isn't installed. Pieces are kept
//! in the cache until the episode is complete, so an interrupted download
//! continues where it stopped. Several pieces download at once, each worker
//! on its own kept-open connection. Ported from isekari's download feature.

use crate::http::Client;
use crate::state;
use crate::ui::{has, info, step};
use crate::{source, App, Player};
use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Pieces downloaded at the same time.
fn parallel() -> usize {
    std::env::var("MAKU_DL_PARALLEL").ok().and_then(|v| v.parse().ok()).filter(|&n| n >= 1).unwrap_or(4)
}

/// Whether `s` names episodes: N, N-M, N- or all.
pub fn is_spec(s: &str) -> bool {
    if s == "all" {
        return true;
    }
    let (a, b) = s.split_once('-').unwrap_or((s, ""));
    !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.chars().all(|c| c.is_ascii_digit())
}

/// The episode numbers of a spec, checked against the episode count (0 = unknown).
pub fn range(spec: &str, count: i64, title: &str) -> Result<Vec<i64>, String> {
    let spec = spec.trim();
    if !is_spec(spec) {
        return Err(format!("Episodes must be N, N-M, N- or all (got \"{spec}\")."));
    }
    let (a, b) = if spec == "all" {
        (1, count)
    } else {
        match spec.split_once('-') {
            Some((a, "")) => (a.parse().unwrap_or(0), count),
            Some((a, b)) => (a.parse().unwrap_or(0), b.parse().unwrap_or(0)),
            None => {
                let n = spec.parse().unwrap_or(0);
                (n, n)
            }
        }
    };
    if b <= 0 {
        return Err("Episode count unknown; give the episodes, like 1-12.".into());
    }
    if a < 1 || a > b {
        return Err(format!("Invalid episode range: {spec}"));
    }
    if count > 0 && b > count {
        return Err(format!("{title} has {count} episodes."));
    }
    Ok((a..=b).collect())
}

/// Where downloads go when -o isn't given.
pub fn default_dir(player: Player) -> PathBuf {
    if let Some(d) = std::env::var("MAKU_DOWNLOAD_DIR").ok().filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    if player == Player::Ish {
        PathBuf::from("/mnt/vlc")
    } else if player == Player::Android {
        // the phone's Download folder (Termux links it after termux-setup-storage)
        state::home().join("storage").join("downloads").join("maku")
    } else {
        state::home().join("Downloads").join("maku")
    }
}

fn mounted(dir: &str) -> bool {
    let table = std::fs::read_to_string("/proc/mounts").ok().or_else(|| {
        std::process::Command::new("mount").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    });
    table.unwrap_or_default().lines().any(|l| l.split_whitespace().any(|f| f == dir))
}

fn check_dir(dir: &Path, player: Player) -> Result<(), String> {
    let vlc = player == Player::Ish && dir == Path::new("/mnt/vlc");
    if player == Player::Android && dir.starts_with(state::home().join("storage")) && !state::home().join("storage").join("downloads").is_dir() {
        return Err("To save downloads in your phone's Download folder, allow Termux to use storage once:\n  termux-setup-storage\nand tap \"Allow\". Then run maku again. (Or save somewhere else with -o FOLDER.)".into());
    }
    if !dir.is_dir() {
        if vlc {
            return Err("To save downloads into VLC, connect VLC's folder to iSH once:\n  mkdir -p /mnt/vlc && mount -t ios . /mnt/vlc\nand pick \"On My iPhone/iPad > VLC\" in the window that opens. Then run maku again.\n(Or save somewhere else with -o FOLDER.)".into());
        }
        std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {} ({e}).", dir.display()))?;
    }
    if vlc && !mounted("/mnt/vlc") {
        return Err("/mnt/vlc is not connected to VLC's folder (iSH forgets it after a restart).\nRun: mount -t ios . /mnt/vlc   and pick \"On My iPhone/iPad > VLC\".".into());
    }
    let probe = dir.join(".maku-write-test");
    std::fs::write(&probe, b"").map_err(|_| format!("Can't write to {}", dir.display()))?;
    let _ = std::fs::remove_file(probe);
    Ok(())
}

/// "4.2 MB/s"
fn rate(bytes: u64, secs: f64) -> String {
    format!("{:.1} MB/s", bytes as f64 / 1_048_576.0 / secs.max(0.1))
}

/// Download the episodes of `spec` of the picked anime into `dir`.
pub fn run(app: &mut App, spec: &str, dir: &Path) -> bool {
    let Some(a) = app.anime.clone() else { return false };
    let eps = match range(spec, a.episodes, &a.title) {
        Ok(e) => e,
        Err(e) => {
            info(&e);
            return false;
        }
    };
    if let Err(e) = check_dir(dir, app.player) {
        info(&e);
        return false;
    }
    if !has("ffmpeg") {
        info("ffmpeg is not installed: saving .ts with a separate .vtt subtitle file (for .mkv on iSH: apk add ffmpeg).");
    }
    if app.player == Player::Ish {
        crate::start_keepalive();
    }
    let total = eps.len();
    let mut failed = Vec::new();
    // saving (ffmpeg, about 20 s per episode on iSH) runs in the background
    // while the next episode downloads; one save at a time
    let mut saving: Option<(i64, std::thread::JoinHandle<Result<String, String>>)> = None;
    let finish = |job: Option<(i64, std::thread::JoinHandle<Result<String, String>>)>, failed: &mut Vec<String>| {
        if let Some((ep, h)) = job {
            match h.join().unwrap_or_else(|_| Err("saving crashed".into())) {
                Ok(msg) => step(&msg),
                Err(e) => {
                    info(&e);
                    failed.push(ep.to_string());
                }
            }
        }
    };
    for (k, ep) in eps.iter().enumerate() {
        info(&format!("[{}/{total}] {} - episode {ep} ({})", k + 1, a.title, app.mode));
        match episode(app, *ep, dir) {
            Ok(Some(job)) => {
                finish(saving.take(), &mut failed);
                if k + 1 < total {
                    step(&format!("Saving {} while the next episode downloads...", job.name));
                } else {
                    step(&format!("Saving {}...", job.name));
                }
                saving = Some((*ep, std::thread::spawn(move || save(job))));
            }
            Ok(None) => {}
            Err(e) => {
                info(&e);
                failed.push(ep.to_string());
            }
        }
    }
    finish(saving.take(), &mut failed);
    failed.sort_by_key(|e| e.parse::<i64>().unwrap_or(0));
    info(&format!("Downloaded {} of {total} episodes to {}", total - failed.len(), dir.display()));
    if !failed.is_empty() {
        info(&format!("Failed episodes: {} (run the same command again to retry)", failed.join(" ")));
    }
    failed.is_empty()
}

fn safe_name(s: &str) -> String {
    s.chars().map(|c| if "/\\:*?\"<>|".contains(c) || c.is_control() { '-' } else { c }).collect()
}

/// Download one episode's pieces and subtitles. Returns the saving job, or
/// None when the episode is already there.
fn episode(app: &mut App, ep: i64, dir: &Path) -> Result<Option<Job>, String> {
    let a = app.anime.clone().ok_or("no anime")?;
    let name = safe_name(&format!("{} - Episode {ep:02} ({})", a.title, app.mode));
    let out = dir.join(&name);
    let done = |ext: &str| std::fs::metadata(out.with_extension_str(ext)).map(|m| m.len() > 0).unwrap_or(false);
    if done("mkv") || done("ts") {
        info(&format!("Already downloaded: {name}"));
        return Ok(None);
    }
    let stream = source::resolve(&mut app.client, a.mal_id, ep, &app.mode, &app.sub_lang)?;
    let (media, url) = crate::load_media(&mut app.client, &stream, &app.quality)?;
    let urls = crate::hls::segments(&media, &url);
    if urls.is_empty() {
        return Err("The playlist has no segments.".into());
    }
    let work = state::cache_dir().join("dl").join(format!("{}-{ep}-{}", a.mal_id, app.mode));
    std::fs::create_dir_all(&work).map_err(|e| format!("Could not create {} ({e}).", work.display()))?;
    pieces(&work, &urls, &stream.referer)?;

    let mut vtt = None;
    if let Some(s) = &stream.sub_url {
        if let Ok(r) = app.client.get_ok(s, &[("Referer", &stream.referer)]) {
            if !r.body.is_empty() && std::fs::write(work.join("sub.vtt"), &r.body).is_ok() {
                vtt = Some(work.join("sub.vtt"));
            }
        }
    }
    Ok(Some(Job { work, n: urls.len(), vtt, out, name, lang: app.sub_lang.clone(), title: format!("{} - Episode {ep}", a.title) }))
}

/// A downloaded episode waiting to be saved.
struct Job {
    work: PathBuf,
    n: usize,
    vtt: Option<PathBuf>,
    out: PathBuf,
    name: String,
    lang: String,
    title: String,
}

/// Save a downloaded episode: .mkv through ffmpeg, or .ts + .vtt without it.
fn save(j: Job) -> Result<String, String> {
    let t = Instant::now();
    let file;
    if has("ffmpeg") {
        let part = j.out.with_extension_str("mkv.part");
        if let Err(e) = save_mkv(&j.work, j.n, j.vtt.as_deref(), &part, &j.lang, &j.title) {
            let _ = std::fs::remove_file(&part);
            return Err(format!("{}: {e}", j.name));
        }
        std::fs::rename(&part, j.out.with_extension_str("mkv")).map_err(|e| format!("Could not save {} ({e}).", j.name))?;
        file = format!("{}.mkv", j.name);
    } else {
        let part = j.out.with_extension_str("ts.part");
        let r = (|| -> std::io::Result<()> {
            let mut f = std::io::BufWriter::new(std::fs::File::create(&part)?);
            for i in 1..=j.n {
                f.write_all(&std::fs::read(j.work.join(format!("{i}.ts")))?)?;
            }
            f.flush()
        })();
        if let Err(e) = r {
            let _ = std::fs::remove_file(&part);
            return Err(format!("Could not write {} ({e}).", part.display()));
        }
        std::fs::rename(&part, j.out.with_extension_str("ts")).map_err(|e| format!("Could not save {} ({e}).", j.name))?;
        if let Some(v) = &j.vtt {
            let _ = std::fs::copy(v, j.out.with_extension_str("vtt"));
        }
        file = format!("{}.ts", j.name);
    }
    let _ = std::fs::remove_dir_all(&j.work);
    Ok(format!("Saved {file} in {:.1}s.", t.elapsed().as_secs_f32()))
}

trait WithExt {
    fn with_extension_str(&self, ext: &str) -> PathBuf;
}

impl WithExt for PathBuf {
    /// Append ".ext" (with_extension would cut names at their last dot).
    fn with_extension_str(&self, ext: &str) -> PathBuf {
        let mut s = self.clone().into_os_string();
        s.push(".");
        s.push(ext);
        PathBuf::from(s)
    }
}

/// Download every missing piece into `work`/N.ts, a few at a time. When the
/// video server answers 429 (too many requests), wait longer each time and
/// continue one piece at a time.
fn pieces(work: &Path, urls: &[String], referer: &str) -> Result<(), String> {
    let n = urls.len();
    let have = |i: usize| std::fs::metadata(work.join(format!("{i}.ts"))).map(|m| m.len() > 0).unwrap_or(false);
    let start = Instant::now();
    let bytes = Arc::new(AtomicU64::new(0));
    let mut workers = parallel();
    let mut wait = Duration::ZERO;
    let mut waited = Duration::ZERO;
    let mut passes = 0;
    loop {
        let missing: VecDeque<usize> = (1..=n).filter(|&i| !have(i)).collect();
        if missing.is_empty() {
            break;
        }
        let queue = Arc::new(Mutex::new(missing));
        let limited = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicUsize::new(n - queue.lock().unwrap().len()));
        let threads: Vec<_> = (0..workers)
            .map(|_| {
                let (queue, limited, done, bytes) = (queue.clone(), limited.clone(), done.clone(), bytes.clone());
                let urls = urls.to_vec();
                let (work, referer) = (work.to_path_buf(), referer.to_string());
                std::thread::spawn(move || {
                    let mut c = Client::new();
                    loop {
                        if limited.load(Ordering::Relaxed) {
                            return;
                        }
                        let Some(i) = queue.lock().unwrap_or_else(|e| e.into_inner()).pop_front() else { return };
                        match c.get(&urls[i - 1], &[("Referer", &referer)]) {
                            Ok(r) if r.ok() && !r.body.is_empty() => {
                                let part = work.join(format!("{i}.ts.part"));
                                if std::fs::write(&part, &r.body).is_ok() && std::fs::rename(&part, work.join(format!("{i}.ts"))).is_ok() {
                                    bytes.fetch_add(r.body.len() as u64, Ordering::Relaxed);
                                    done.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                            Ok(r) if r.status == 429 => {
                                limited.store(true, Ordering::Relaxed);
                                return;
                            }
                            // other failures are retried in the next pass
                            _ => {}
                        }
                    }
                })
            })
            .collect();
        while threads.iter().any(|t| !t.is_finished()) {
            progress(done.load(Ordering::Relaxed), n, bytes.load(Ordering::Relaxed), start);
            crate::ui::sleep(Duration::from_millis(500));
        }
        for t in threads {
            let _ = t.join();
        }
        progress(done.load(Ordering::Relaxed), n, bytes.load(Ordering::Relaxed), start);
        if limited.load(Ordering::Relaxed) {
            if waited >= Duration::from_secs(900) {
                eprintln!();
                return Err("The video server kept refusing (too many requests). Try again later.".into());
            }
            // slow down: one piece at a time from now on, waiting longer each time
            wait = (wait * 2).clamp(Duration::from_secs(15), Duration::from_secs(120));
            workers = 1;
            eprintln!();
            info(&format!("  The video server asks maku to slow down; waiting {}s...", wait.as_secs()));
            crate::ui::sleep(wait);
            waited += wait;
            continue;
        }
        wait = Duration::ZERO;
        waited = Duration::ZERO;
        passes += 1;
        if passes >= 5 {
            break;
        }
        if (1..=n).any(|i| !have(i)) {
            crate::ui::sleep(Duration::from_secs(3));
        }
    }
    eprintln!();
    let b = bytes.load(Ordering::Relaxed);
    if b > 0 {
        step(&format!("Downloaded {} MB in {}s ({})", b / 1_048_576, start.elapsed().as_secs(), rate(b, start.elapsed().as_secs_f64())));
    }
    let left = (1..=n).filter(|&i| !have(i)).count();
    if left > 0 {
        return Err(format!("Could not download {left} of {n} pieces; run the same command again to continue."));
    }
    Ok(())
}

fn progress(done: usize, n: usize, bytes: u64, start: Instant) {
    let r = if bytes > 0 { format!(", {}", rate(bytes, start.elapsed().as_secs_f64())) } else { String::new() };
    eprint!("\r  {done}/{n} pieces ({}%){r}   ", done * 100 / n.max(1));
    let _ = std::io::stderr().flush();
}

/// Join the pieces into an .mkv with the subtitles inside, through ffmpeg.
/// The pieces are fed through ffmpeg's input, like `cat ... | ffmpeg -i -`:
/// on iSH that measured faster than ffmpeg opening the pieces itself
/// (concat protocol: 26.9 s vs 10-15 s for one episode).
fn save_mkv(work: &Path, n: usize, vtt: Option<&Path>, out: &Path, lang: &str, title: &str) -> Result<(), String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut c = Command::new("ffmpeg");
    c.args(["-v", "error", "-y", "-i", "-"]);
    if let Some(v) = vtt {
        c.arg("-i").arg(v);
    }
    c.args(["-map", "0:v", "-map", "0:a"]);
    if vtt.is_some() {
        c.args(["-map", "1:s"]);
    }
    c.args(["-c", "copy"]);
    if vtt.is_some() {
        c.args(["-c:s", "srt", "-metadata:s:s:0"]).arg(format!("title={lang}")).args(["-disposition:s:0", "default"]);
    }
    c.arg("-metadata").arg(format!("title={title}")).args(["-f", "matroska"]).arg(out);
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::null()).spawn().map_err(|e| format!("Could not start ffmpeg ({e})."))?;
    let mut stdin = child.stdin.take().ok_or("ffmpeg has no input")?;
    let mut fed = Ok(());
    // one reused buffer instead of a new allocation per piece
    let mut buf = vec![0u8; 1 << 20];
    'pieces: for i in 1..=n {
        let mut f = match std::fs::File::open(work.join(format!("{i}.ts"))) {
            Ok(f) => f,
            Err(e) => {
                fed = Err(e);
                break;
            }
        };
        loop {
            match f.read(&mut buf) {
                Ok(0) => break,
                Ok(k) => {
                    if let Err(e) = stdin.write_all(&buf[..k]) {
                        fed = Err(e);
                        break 'pieces;
                    }
                }
                Err(e) => {
                    fed = Err(e);
                    break 'pieces;
                }
            }
        }
    }
    drop(stdin);
    let status = child.wait().map_err(|e| format!("ffmpeg failed ({e})."))?;
    if !status.success() || fed.is_err() {
        return Err("ffmpeg failed to save the episode.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs() {
        assert!(is_spec("5") && is_spec("1-12") && is_spec("13-") && is_spec("all"));
        assert!(!is_spec("frieren") && !is_spec("-3") && !is_spec("1-x") && !is_spec("86b"));
        assert_eq!(range("3", 12, "x").unwrap(), vec![3]);
        assert_eq!(range("10-", 12, "x").unwrap(), vec![10, 11, 12]);
        assert_eq!(range("all", 3, "x").unwrap(), vec![1, 2, 3]);
        assert!(range("1-13", 12, "x").is_err());
        assert!(range("all", 0, "x").is_err());
        assert!(range("5-3", 12, "x").is_err());
    }

    #[test]
    fn names() {
        assert_eq!(safe_name("Re:Zero / S2? <x>"), "Re-Zero - S2- -x-");
        assert_eq!(PathBuf::from("/d/Mob Psycho 100 - Episode 03 (sub)").with_extension_str("mkv"), PathBuf::from("/d/Mob Psycho 100 - Episode 03 (sub).mkv"));
    }
}
