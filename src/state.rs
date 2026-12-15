//! Saved data, in the same plain-text formats as kari, so kari's files can be
//! imported as they are:
//!   history     anilist_id<TAB>mal_id<TAB>ep<TAB>ep_count<TAB>mode<TAB>title (newest first)
//!   watchlist   one name per line, searched when picked
//!   following   anilist_id<TAB>title<TAB>checked (0|1)<TAB>episodes out when followed
//!   news        kind<TAB>anilist_id<TAB>mal_id<TAB>episodes<TAB>title<TAB>start_ep<TAB>label
//!   news_known  related anime ids not to report (seen or dismissed)
//!   news_seen   news items already shown in the News menu (kind:id:episodes)
//!   news_day    date of the last automatic news check
//! Also the messages repeated at the top of the next screen after a clear.

use std::path::PathBuf;
use std::sync::Mutex;

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

pub fn home() -> PathBuf {
    // Windows: USERPROFILE first, so Git Bash (which sets HOME) and PowerShell agree
    let (a, b) = if cfg!(windows) { ("USERPROFILE", "HOME") } else { ("HOME", "USERPROFILE") };
    env(a).or_else(|| env(b)).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// Windows keeps program data in %LOCALAPPDATA%\maku.
#[cfg(windows)]
fn local_app_data() -> PathBuf {
    env("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| home().join("AppData").join("Local"))
}

fn state_base() -> PathBuf {
    if let Some(x) = env("XDG_STATE_HOME") {
        return PathBuf::from(x);
    }
    #[cfg(windows)]
    return local_app_data();
    #[cfg(not(windows))]
    home().join(".local/state")
}

pub fn dir() -> PathBuf {
    state_base().join("maku")
}

pub fn cache_dir() -> PathBuf {
    if let Some(x) = env("XDG_CACHE_HOME") {
        return PathBuf::from(x).join("maku");
    }
    #[cfg(windows)]
    return local_app_data().join("maku").join("cache");
    #[cfg(not(windows))]
    home().join(".cache").join("maku")
}

pub fn path(name: &str) -> PathBuf {
    dir().join(name)
}

/// A text file's contents; lines that aren't UTF-8 (e.g. names typed with
/// accents in an older encoding) are read as Latin-1 instead of failing.
pub fn read_text(p: &std::path::Path) -> Option<String> {
    let bytes = std::fs::read(p).ok()?;
    if let Ok(s) = String::from_utf8(bytes.clone()) {
        return Some(s);
    }
    let lines: Vec<String> = bytes
        .split(|&b| b == b'\n')
        .map(|l| String::from_utf8(l.to_vec()).unwrap_or_else(|_| l.iter().map(|&b| b as char).collect()))
        .collect();
    Some(lines.join("\n"))
}

/// The non-empty lines of a saved file (none when it doesn't exist).
pub fn lines(name: &str) -> Vec<String> {
    read_text(&path(name))
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Replace a saved file (through a temporary file, so it is never half written).
pub fn write(name: &str, lines: &[String]) {
    let _ = std::fs::create_dir_all(dir());
    let mut s = lines.join("\n");
    if !s.is_empty() {
        s.push('\n');
    }
    let tmp = path(&format!("{name}.tmp"));
    if std::fs::write(&tmp, s).is_ok() {
        let _ = std::fs::rename(&tmp, path(name));
    }
}

pub fn append(name: &str, line: &str) {
    let mut l = lines(name);
    l.push(line.to_string());
    write(name, &l);
}

pub fn count(name: &str) -> usize {
    lines(name).len()
}

pub fn read(name: &str) -> String {
    read_text(&path(name)).unwrap_or_default().trim().to_string()
}

pub fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

// ---------- history ----------

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: i64,
    pub mal_id: i64,
    pub ep: i64,
    pub count: i64,
    pub mode: String,
    pub title: String,
    /// When it was last watched (unix seconds; 0 = unknown, e.g. kari's lines).
    /// Optional 7th field, used to merge histories from different devices.
    pub time: i64,
}

impl Entry {
    pub fn parse(l: &str) -> Option<Entry> {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 6 {
            return None;
        }
        Some(Entry {
            id: f[0].parse().ok()?,
            mal_id: f[1].parse().ok()?,
            ep: f[2].parse().unwrap_or(0),
            count: f[3].parse().unwrap_or(0),
            mode: f[4].to_string(),
            title: f[5].to_string(),
            time: f.get(6).and_then(|t| t.trim().parse().ok()).unwrap_or(0),
        })
    }
    pub fn line(&self) -> String {
        let l = format!("{}\t{}\t{}\t{}\t{}\t{}", self.id, self.mal_id, self.ep, self.count, self.mode, clean(&self.title));
        if self.time > 0 {
            format!("{l}\t{}", self.time)
        } else {
            l
        }
    }
    pub fn finished(&self) -> bool {
        self.count > 0 && self.ep >= self.count
    }
    /// "Title - watched ep 5/24 (sub, next: ep 6)"
    pub fn label(&self) -> String {
        let total = if self.count > 0 { self.count.to_string() } else { "?".into() };
        let s = if self.finished() { "finished".to_string() } else { format!("next: ep {}", self.ep + 1) };
        format!("{} - watched ep {}/{total} ({}, {s})", self.title, self.ep, self.mode)
    }
}

/// Now, in unix seconds.
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn history() -> Vec<Entry> {
    lines("history").iter().filter_map(|l| Entry::parse(l)).collect()
}

/// Put this entry first, replacing the older entry of the same anime.
pub fn record(e: &Entry) {
    let mut out = vec![e.line()];
    out.extend(lines("history").into_iter().filter(|l| Entry::parse(l).map(|o| o.id) != Some(e.id)));
    write("history", &out);
}

pub fn forget(id: i64) {
    let out: Vec<String> = lines("history").into_iter().filter(|l| Entry::parse(l).map(|o| o.id) != Some(id)).collect();
    write("history", &out);
}

// ---------- importing kari's data ----------

/// Copy kari's (isekari's) saved data. Copied, not moved, so kari keeps
/// working until maku can do everything it does. The history is merged once;
/// any other list maku doesn't have yet is copied whenever it's missing (so a
/// list skipped earlier still arrives).
pub fn import_kari() {
    let kari = state_base().join("kari");
    if !kari.is_dir() {
        return;
    }
    let _ = std::fs::create_dir_all(dir());
    let marker = path(".imported-from-kari");
    let mut got = Vec::new();
    if !marker.exists() {
        if let Some(theirs) = read_text(&kari.join("history")) {
            // keep what maku already has (newer), then kari's other anime
            let mine = lines("history");
            let ids: Vec<Option<i64>> = mine.iter().map(|l| Entry::parse(l).map(|e| e.id)).collect();
            let mut out = mine.clone();
            out.extend(theirs.lines().filter(|l| Entry::parse(l).is_some_and(|e| !ids.contains(&Some(e.id)))).map(str::to_string));
            write("history", &out);
            got.push("history");
        }
        let _ = std::fs::write(&marker, "");
    }
    for name in ["watchlist", "following", "news", "news_known", "news_seen", "news_day"] {
        if path(name).exists() {
            continue;
        }
        let Some(theirs) = read_text(&kari.join(name)) else { continue };
        let theirs: Vec<String> = theirs.lines().map(|l| l.trim_end_matches('\r').to_string()).filter(|l| !l.is_empty()).collect();
        write(name, &theirs);
        match name {
            "watchlist" => got.push("watchlist"),
            "following" => got.push("following list"),
            _ => {}
        }
    }
    if !got.is_empty() {
        say(&format!("Imported your {} from kari.", got.join(", ")));
    }
}

// ---------- messages repeated after the screen is cleared ----------

static NOTES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// An info message that is shown again after the next screen clear.
pub fn say(msg: &str) {
    crate::ui::info(msg);
    NOTES.lock().unwrap_or_else(|e| e.into_inner()).push(msg.to_string());
}

/// Clear the screen, then repeat the messages said since the last clear.
pub fn screen() {
    crate::ui::clear();
    let notes: Vec<String> = std::mem::take(&mut *NOTES.lock().unwrap_or_else(|e| e.into_inner()));
    if !notes.is_empty() {
        for n in &notes {
            crate::ui::info(n);
        }
        eprintln!();
    }
}

// ---------- dates ----------

/// Today's local date as YYYY-MM-DD.
pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    #[cfg(unix)]
    let secs = {
        let t = secs as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        if unsafe { !libc::localtime_r(&t, &mut tm).is_null() } {
            secs + tm.tm_gmtoff as i64
        } else {
            secs
        }
    };
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct SystemTime([u16; 8]); // year, month, weekday, day, hour, ...
        extern "system" {
            fn GetLocalTime(t: *mut SystemTime);
        }
        let mut t = SystemTime::default();
        unsafe { GetLocalTime(&mut t) };
        if t.0[0] >= 2000 {
            return format!("{:04}-{:02}-{:02}", t.0[0], t.0[1], t.0[3]);
        }
    }
    // days since 1970-01-01 to a civil date (Howard Hinnant's algorithm)
    let z = secs.div_euclid(86400) + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries() {
        let e = Entry::parse("113415\t40748\t5\t24\tsub\tJUJUTSU KAISEN").unwrap();
        assert_eq!(e.label(), "JUJUTSU KAISEN - watched ep 5/24 (sub, next: ep 6)");
        assert_eq!(e.line(), "113415\t40748\t5\t24\tsub\tJUJUTSU KAISEN");
        let t = Entry::parse("1\t2\t3\t4\tdub\tX\t1765000000").unwrap();
        assert_eq!(t.time, 1765000000);
        assert_eq!(t.line(), "1\t2\t3\t4\tdub\tX\t1765000000");
        assert!(Entry::parse("1\t1\t26\t26\tsub\tCowboy Bebop").unwrap().finished());
        assert!(Entry::parse("bad").is_none());
    }

    #[test]
    fn latin1_lines() {
        let p = std::env::temp_dir().join(format!("maku-test-{}", std::process::id()));
        std::fs::write(&p, b"dandadan\nPok\xe9mon\n").unwrap();
        assert_eq!(read_text(&p).unwrap(), "dandadan\nPok\u{e9}mon\n");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn date_format() {
        let d = today();
        assert_eq!(d.len(), 10);
        assert!(d.starts_with("20"));
    }
}
