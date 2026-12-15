//! Sync between devices through a private (secret) GitHub gist, so you can
//! continue on the PC what you watched on the iPad. Each device has its own
//! token (classic token with the "gist" scope); the gist is found by its
//! description, so a second device only needs a token of the same account.
//!
//! Synced: history, watchlist, following. Each file is compared with a copy
//! of how it was at the last sync:
//!   - only the other device changed it  -> take theirs
//!   - only this device changed it       -> upload ours
//!   - both changed it                   -> merge (history: newest entry of each
//!                                          anime wins; lists: union)
//! So things removed on one device are removed on the other too.

use crate::http::Client;
use crate::state::{self, Entry};
use crate::ui;
use serde_json::{json, Value};
use std::collections::HashMap;

const DESC: &str = "maku sync (managed by maku, please don't edit)";
const FILES: [&str; 3] = ["history", "watchlist", "following"];
fn api_base() -> String {
    std::env::var("MAKU_SYNC_API").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "https://api.github.com".into())
}

fn token() -> Option<String> {
    let t = state::read("sync_token");
    (!t.is_empty()).then_some(t)
}

fn gist_id() -> Option<String> {
    let g = state::read("sync_gist");
    (!g.is_empty()).then_some(g)
}

pub fn enabled() -> bool {
    token().is_some() && gist_id().is_some()
}

/// A GitHub API call: (status, JSON body).
fn api(c: &mut Client, method: &str, path: &str, tok: &str, body: Option<Value>) -> Result<(u16, Value), String> {
    let auth = format!("Bearer {tok}");
    let mut h = vec![("Authorization", auth.as_str()), ("Accept", "application/vnd.github+json"), ("X-GitHub-Api-Version", "2022-11-28")];
    let bytes = body.map(|b| b.to_string().into_bytes());
    if bytes.is_some() {
        h.push(("Content-Type", "application/json"));
    }
    let r = c.request(method, &format!("{}{path}", api_base()), &h, bytes.as_deref()).map_err(|e| format!("no connection ({e})"))?;
    let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
    match r.status {
        401 => Err("GitHub rejected the token (expired, revoked or mistyped). Run: maku --sync".into()),
        403 | 429 => Err(format!("GitHub refused ({}), try again later.", v["message"].as_str().unwrap_or("rate limit"))),
        s if (200..300).contains(&s) => Ok((s, v)),
        s => Err(format!("GitHub answered {s} ({})", v["message"].as_str().unwrap_or("?"))),
    }
}

// ---------- the sync itself ----------

fn base_path(name: &str) -> std::path::PathBuf {
    state::path(&format!(".sync-base-{name}"))
}

fn base_lines(name: &str) -> Option<Vec<String>> {
    state::read_text(&base_path(name)).map(|t| to_lines(&t))
}

fn to_lines(t: &str) -> Vec<String> {
    t.lines().map(|l| l.trim_end_matches('\r').to_string()).filter(|l| !l.is_empty()).collect()
}

/// History from two devices: one entry per anime, the most recently watched
/// one (equal times: the further episode), newest first.
pub fn merge_history(a: &[String], b: &[String]) -> Vec<String> {
    let mut order: Vec<i64> = Vec::new();
    let mut best: HashMap<i64, Entry> = HashMap::new();
    for e in a.iter().chain(b).filter_map(|l| Entry::parse(l)) {
        match best.get(&e.id) {
            None => {
                order.push(e.id);
                best.insert(e.id, e);
            }
            Some(cur) if e.time > cur.time || (e.time == cur.time && e.ep > cur.ep) => {
                best.insert(e.id, e);
            }
            _ => {}
        }
    }
    let mut out: Vec<Entry> = order.iter().filter_map(|id| best.remove(id)).collect();
    out.sort_by(|x, y| y.time.cmp(&x.time)); // stable: unknown times keep their order
    out.iter().map(Entry::line).collect()
}

/// Lists: ours, then what only the other device has (same key = same item).
fn merge_list(name: &str, a: &[String], b: &[String]) -> Vec<String> {
    let key = |l: &str| {
        if name == "following" {
            l.split('\t').next().unwrap_or("").to_string()
        } else {
            l.to_lowercase()
        }
    };
    let mut seen: Vec<String> = a.iter().map(|l| key(l)).collect();
    let mut out = a.to_vec();
    for l in b {
        let k = key(l);
        if !seen.contains(&k) {
            seen.push(k);
            out.push(l.clone());
        }
    }
    out
}

/// What a file becomes: (result, upload needed).
fn decide(name: &str, local: &[String], remote: &[String], base: Option<&[String]>) -> (Vec<String>, bool) {
    if local == remote {
        return (local.to_vec(), false);
    }
    if base == Some(local) {
        return (remote.to_vec(), false);
    }
    if base == Some(remote) {
        return (local.to_vec(), true);
    }
    let merged = if name == "history" { merge_history(local, remote) } else { merge_list(name, local, remote) };
    let push = merged != remote;
    (merged, push)
}

/// Bring this device and the gist to the same state. Returns what changed here.
pub fn run(c: &mut Client) -> Result<Vec<&'static str>, String> {
    let (tok, id) = match (token(), gist_id()) {
        (Some(t), Some(i)) => (t, i),
        _ => return Err("sync is not set up (maku --sync)".into()),
    };
    let (_, g) = api(c, "GET", &format!("/gists/{id}"), &tok, None)?;
    let mut pulled = Vec::new();
    let mut upload = serde_json::Map::new();
    let mut results: Vec<(&str, Vec<String>, bool)> = Vec::new();
    for name in FILES {
        let remote = g["files"][name]["content"].as_str().map(to_lines).unwrap_or_default();
        let local = state::lines(name);
        let base = base_lines(name);
        let (result, push) = decide(name, &local, &remote, base.as_deref());
        if result != local {
            state::write(name, &result);
            pulled.push(name);
        }
        if push {
            let text = if result.is_empty() { "\n".to_string() } else { result.join("\n") + "\n" };
            upload.insert(name.to_string(), json!({ "content": text }));
        }
        results.push((name, result, push));
    }
    if !upload.is_empty() {
        api(c, "PATCH", &format!("/gists/{id}"), &tok, Some(json!({ "files": upload })))?;
    }
    for (name, result, _) in results {
        let _ = std::fs::write(base_path(name), if result.is_empty() { String::new() } else { result.join("\n") + "\n" });
    }
    Ok(pulled)
}

/// Sync quietly when it is set up: a note only when something arrived from
/// another device, one line when it failed. Never stops maku.
pub fn auto(c: &mut Client) {
    if !enabled() {
        return;
    }
    match run(c) {
        Ok(p) if !p.is_empty() => state::say(&format!("Synced from your other device: {}.", p.join(", "))),
        Ok(_) => {}
        Err(e) => ui::info(&format!("Sync failed: {e}")),
    }
}

// ---------- setup (maku --sync) ----------

fn find_gist(c: &mut Client, tok: &str) -> Result<Option<String>, String> {
    for page in 1..=5 {
        let (_, v) = api(c, "GET", &format!("/gists?per_page=100&page={page}"), tok, None)?;
        let list = v.as_array().cloned().unwrap_or_default();
        if let Some(g) = list.iter().find(|g| g["description"].as_str() == Some(DESC)) {
            return Ok(g["id"].as_str().map(str::to_string));
        }
        if list.len() < 100 {
            break;
        }
    }
    Ok(None)
}

fn save_token(tok: &str) {
    let _ = std::fs::create_dir_all(state::dir());
    let p = state::path("sync_token");
    let _ = std::fs::write(&p, format!("{tok}\n"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
}

fn forget_sync() {
    for n in ["sync_token", "sync_gist"] {
        let _ = std::fs::remove_file(state::path(n));
    }
    for n in FILES {
        let _ = std::fs::remove_file(base_path(n));
    }
}

/// `maku --sync`: set up, sync now, or disconnect.
pub fn setup(c: &mut Client) {
    if enabled() {
        ui::info("Sync is on (private GitHub gist).");
        let a = ui::prompt("Enter = sync now, d = disconnect this device, anything else = leave: ");
        match a.trim() {
            "" => match run(c) {
                Ok(p) if p.is_empty() => ui::info("Synced. Nothing new from the other device."),
                Ok(p) => ui::info(&format!("Synced. Updated here: {}.", p.join(", "))),
                Err(e) => ui::die(&format!("Sync failed: {e}")),
            },
            "d" | "D" => {
                forget_sync();
                ui::info("This device is disconnected. Your data stays here and in the gist (delete the gist on github.com to remove it).");
            }
            _ => {}
        }
        return;
    }
    eprintln!(
        "Sync keeps your history, watchlist and following list the same on all your devices,\n\
         through a private GitHub gist of your own account. You need a token per device:\n\n\
         \x20 1. Open https://github.com/settings/tokens/new  (a classic token)\n\
         \x20 2. Note: maku, tick only the \"gist\" box, expiration as you like\n\
         \x20 3. Generate, copy the token (ghp_...) and paste it here\n\
         \x20    (the same token works on every device, or make one per device)\n"
    );
    let tok = ui::prompt("Token (Enter cancels): ");
    let tok = tok.trim();
    if tok.is_empty() {
        return;
    }
    let found = find_gist(c, tok).unwrap_or_else(|e| ui::die(&e));
    let (id, fresh) = match found {
        Some(id) => (id, false),
        None => {
            let mut files = serde_json::Map::new();
            for n in FILES {
                let l = state::lines(n);
                let text = if l.is_empty() { "\n".to_string() } else { l.join("\n") + "\n" };
                files.insert(n.to_string(), json!({ "content": text }));
            }
            let (_, v) = api(c, "POST", "/gists", tok, Some(json!({ "description": DESC, "public": false, "files": files }))).unwrap_or_else(|e| ui::die(&format!("{e}\nMake sure the token has the \"gist\" permission.")));
            (v["id"].as_str().unwrap_or_default().to_string(), true)
        }
    };
    if id.is_empty() {
        ui::die("GitHub did not return the gist.");
    }
    save_token(tok);
    let _ = std::fs::write(state::path("sync_gist"), format!("{id}\n"));
    ui::info(if fresh { "Created your private sync gist." } else { "Found your sync gist from another device." });
    match run(c) {
        Ok(p) if p.is_empty() => ui::info("Sync is on."),
        Ok(p) => ui::info(&format!("Sync is on. Brought here: {}.", p.join(", "))),
        Err(e) => ui::die(&format!("Sync failed: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn history_newest_wins() {
        let a = v(&["1\t10\t5\t12\tsub\tA\t200", "2\t20\t1\t12\tsub\tB\t100"]);
        let b = v(&["2\t20\t4\t12\tsub\tB\t300", "3\t30\t2\t12\tsub\tC"]);
        let m = merge_history(&a, &b);
        assert_eq!(m, v(&["2\t20\t4\t12\tsub\tB\t300", "1\t10\t5\t12\tsub\tA\t200", "3\t30\t2\t12\tsub\tC"]));
    }

    #[test]
    fn who_changed() {
        let base = v(&["a", "b"]);
        // only the other device changed: take theirs (deletions included)
        assert_eq!(decide("watchlist", &base, &v(&["a"]), Some(&base)), (v(&["a"]), false));
        // only we changed: upload
        assert_eq!(decide("watchlist", &v(&["a", "b", "c"]), &base, Some(&base)), (v(&["a", "b", "c"]), true));
        // both: union
        assert_eq!(decide("watchlist", &v(&["a", "x"]), &v(&["a", "y"]), Some(&base)), (v(&["a", "x", "y"]), true));
        // never synced here: union, nothing lost
        assert_eq!(decide("watchlist", &v(&["a"]), &v(&["B"]), None), (v(&["a", "B"]), true));
        assert_eq!(decide("watchlist", &v(&["a"]), &v(&["a"]), None), (v(&["a"]), false));
    }

    #[test]
    fn following_same_id() {
        let m = merge_list("following", &v(&["5\tA\t0\t3"]), &v(&["5\tA\t1\t4", "6\tB\t0\t1"]));
        assert_eq!(m, v(&["5\tA\t0\t3", "6\tB\t0\t1"]));
    }
}
