//! Self-update from GitHub releases: `maku -u` installs the newest stable
//! release, `maku -U` the newest one including test versions. Release tags
//! are maku-<version>; each holds one program file per platform.

use crate::http::Client;
use crate::ui::{die, info};

pub fn repo() -> String {
    std::env::var("MAKU_REPO").ok().filter(|r| !r.is_empty()).unwrap_or_else(|| "AeroDyn4m1c/maku".into())
}

/// The release file for this device.
fn asset_name() -> Option<&'static str> {
    if cfg!(all(target_os = "linux", target_arch = "x86")) {
        Some("maku-ish")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("maku-linux-x86_64")
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some("maku-linux-arm64")
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("maku-windows-x86_64.exe")
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("maku-macos-arm64")
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some("maku-macos-x86_64")
    } else {
        None
    }
}

pub fn run(include_tests: bool) -> ! {
    let Some(asset) = asset_name() else { die("No maku builds for this device yet.") };
    // installed by a package manager (AUR maku-bin puts it in /usr/bin): that one updates it
    if cfg!(target_os = "linux") && std::env::current_exe().is_ok_and(|p| p.starts_with("/usr")) {
        die("This maku was installed with your package manager (AUR: maku-bin).\nUpdate it with: yay -Syu maku-bin");
    }
    let mut c = Client::new();
    let url = format!("https://api.github.com/repos/{}/releases?per_page=50", repo());
    let r = c
        .get_ok(&url, &[("Accept", "application/vnd.github+json"), ("X-GitHub-Api-Version", "2022-11-28")])
        .unwrap_or_else(|e| die(&format!("Could not check for updates ({e}).")));
    let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
    // the highest version (GitHub's list order isn't reliable)
    let rel = v.as_array().into_iter().flatten().filter(|r| {
        r["tag_name"].as_str().is_some_and(|t| t.starts_with("maku-"))
            && r["draft"].as_bool() != Some(true)
            && (include_tests || r["prerelease"].as_bool() != Some(true))
            && r["assets"].as_array().is_some_and(|a| a.iter().any(|a| a["name"].as_str() == Some(asset)))
    })
    .max_by(|a, b| {
        let v = |r: &serde_json::Value| version_key(r["tag_name"].as_str().unwrap_or("").trim_start_matches("maku-"));
        v(a).cmp(&v(b))
    });
    let Some(rel) = rel else {
        if include_tests {
            die("No maku release for this device found.");
        }
        die("No stable maku release yet. Test versions: maku -U");
    };
    let tag = rel["tag_name"].as_str().unwrap_or("");
    let version = tag.trim_start_matches("maku-");
    let current = env!("CARGO_PKG_VERSION");
    let dl = rel["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["name"].as_str() == Some(asset))
        .and_then(|a| a["browser_download_url"].as_str())
        .unwrap_or_default()
        .to_string();
    let self_path = std::env::current_exe().unwrap_or_else(|e| die(&format!("Can't find maku's own file ({e}).")));
    let mine = std::fs::read(&self_path).unwrap_or_default();
    info(&format!("Downloading maku {version}..."));
    let new = c.get_ok(&dl, &[]).unwrap_or_else(|e| die(&format!("Download failed ({e}).")));
    if new.body.len() < 100_000 {
        die("The download does not look like maku.");
    }
    if new.body == mine || version == current {
        info(&format!("maku is already up to date ({current})."));
        std::process::exit(0);
    }
    install(&self_path, &new.body);
    info(&format!("maku updated: {current} -> {version}"));
    std::process::exit(0)
}

/// Sort key for versions like 3.0.0, 3.0.0-alpha.3, 3.0.0-rc.1: numbers
/// compare as numbers, and a release sorts after its pre-releases.
fn version_key(v: &str) -> (Vec<u64>, bool, Vec<(u64, String)>) {
    let (main, pre) = match v.split_once('-') {
        Some((m, p)) => (m, Some(p)),
        None => (v, None),
    };
    let nums = main.split('.').map(|n| n.parse().unwrap_or(0)).collect();
    let pre_parts = pre
        .map(|p| p.split('.').map(|x| x.parse::<u64>().map(|n| (n, String::new())).unwrap_or((0, x.to_string()))).collect())
        .unwrap_or_default();
    (nums, pre.is_none(), pre_parts)
}

fn install(path: &std::path::Path, data: &[u8]) {
    let tmp = path.with_extension("new");
    let fail = |e: std::io::Error| -> ! { die(&format!("Could not replace {} ({e}).", path.display())) };
    std::fs::write(&tmp, data).unwrap_or_else(|e| fail(e));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).unwrap_or_else(|e| fail(e));
    }
    #[cfg(windows)]
    {
        // a running .exe can't be overwritten, but it can be renamed away
        let old = path.with_extension("old");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(path, &old).unwrap_or_else(|e| fail(e));
    }
    std::fs::rename(&tmp, path).unwrap_or_else(|e| fail(e));
}

#[cfg(test)]
mod tests {
    use super::version_key as k;

    #[test]
    fn versions() {
        assert!(k("3.0.0-alpha.3") > k("3.0.0-alpha.2"));
        assert!(k("3.0.0-alpha.10") > k("3.0.0-alpha.9"));
        assert!(k("3.0.0") > k("3.0.0-rc.1"));
        assert!(k("3.0.0-beta.1") > k("3.0.0-alpha.9"));
        assert!(k("3.1.0-alpha.1") > k("3.0.0"));
        assert!(k("3.0.10") > k("3.0.9"));
    }
}
