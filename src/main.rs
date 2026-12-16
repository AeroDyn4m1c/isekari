//! maku: stream anime from the terminal and watch it in mpv (VLC on iPad/iPhone).
//! Successor of isekari (kari for iSH), itself a port of the anime part of
//! kari by Dhairya (https://github.com/dhairya3391/kari, MIT).

mod dns;
mod download;
mod hls;
mod http;
mod menus;
mod news;
mod order;
mod proxy;
mod source;
mod state;
mod sync;
mod ui;
mod update;

use http::Client;
use source::Anime;
use std::collections::HashSet;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use ui::{die, info, step};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Player {
    /// iPad/iPhone: VLC through the local proxy, opened with a tappable link.
    Ish,
    /// Android (Termux): the same proxy, opened in a video app (mpv or VLC).
    Android,
    Mpv,
    Vlc,
    /// Only print the stream details.
    Link,
}

pub struct App {
    pub client: Client,
    pub mode: String,
    pub quality: String,
    pub sub_lang: String,
    pub player: Player,
    port: u16,
    proxy: Option<proxy::Proxy>,
    keepalive: bool,
    pub anime: Option<Anime>,
    pub ep: i64,
    /// The watchlist entry being started (removed once it plays).
    pub from_watchlist: Option<String>,
    /// Anime already asked about following in this session.
    pub asked_follow: HashSet<i64>,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn is_ish() -> bool {
    Command::new("uname")
        .arg("-a")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("ish"))
        .unwrap_or(false)
}

/// Termux on Android (the Android build is a static Linux program).
pub fn is_android() -> bool {
    cfg!(target_os = "linux")
        && (env("TERMUX_VERSION").is_some() || env("ANDROID_ROOT").is_some() || std::path::Path::new("/system/bin/app_process").exists())
}

fn detect_player() -> Player {
    match env("MAKU_PLAYER").map(|p| p.to_ascii_lowercase()).as_deref() {
        Some("ish") => return Player::Ish,
        Some("android") => return Player::Android,
        Some("mpv") => return Player::Mpv,
        Some("vlc") => return Player::Vlc,
        Some("link") => return Player::Link,
        _ => {}
    }
    if is_android() {
        Player::Android
    } else if cfg!(target_os = "linux") && is_ish() {
        Player::Ish
    } else if ui::has("mpv") {
        Player::Mpv
    } else if ui::find_vlc().is_some() {
        Player::Vlc
    } else {
        Player::Link
    }
}

fn usage() {
    println!(
        "maku {VERSION} - stream anime in mpv (VLC on iPad/iPhone) from the terminal

Usage: maku [options] [anime]

With no anime, maku opens the start menu: continue watching, watchlist,
following, news and history, or type a name to search.

Options:
  -c, --continue          continue watching from history
  -D, --download          download instead of playing; episodes after the anime
                          (N, N-M, N- or all) or asked for: maku -D frieren 1-12
  -o, --output DIR        download folder (default: VLC's folder /mnt/vlc on iSH,
                          Download/maku on Android, ~/Downloads/maku elsewhere)
  -d, --dub               play the English dub
  -e, --episode N         start at episode N
  -q, --quality Q         best | worst | 1080 | 720 | 480 | 360
  -s, --sub-lang LANG     subtitle language (default: English, \"none\" to disable)
  -p, --player P          ish | android | mpv | vlc | link  (default: auto)
  -w, --watchlist [NAME]  add NAME to the watchlist, or open the watchlist
  -f, --follow [NAME]     search NAME and follow it for news, or open the following list
  -n, --news              check followed anime for new seasons, movies, episodes
  -W, --watch-order NAME  seasons, movies, OVAs and spin-offs in release order
      --delete-history    clear the watch history
  -S, --sync              set up or run sync between devices (private GitHub gist)
  -u, --update            update maku to the newest version
  -U, --update-test       install the newest test version (-u goes back)
  -V, --version           print the version
  -h, --help              show this help

Examples:
  maku
  maku frieren
  maku -d -e 5 one piece
  maku -W \"my hero academia\"
  maku -w dandadan"
    );
}

fn main() {
    ui::init();
    let mut args = std::env::args().skip(1);
    let mut words: Vec<String> = Vec::new();
    let mut start_ep: Option<i64> = None;
    let mut app = App {
        client: Client::new(),
        mode: env("MAKU_MODE").unwrap_or_else(|| "sub".into()),
        quality: env("MAKU_QUALITY").unwrap_or_else(|| "best".into()),
        sub_lang: env("MAKU_SUB_LANG").unwrap_or_else(|| "English".into()),
        player: Player::Link,
        port: env("MAKU_PORT").and_then(|p| p.parse().ok()).unwrap_or(8642),
        proxy: None,
        keepalive: false,
        anime: None,
        ep: 1,
        from_watchlist: None,
        asked_follow: HashSet::new(),
    };
    let (mut want_continue, mut want_watchlist, mut want_follow, mut want_news, mut want_order) = (false, false, false, false, false);
    let mut want_download = false;
    let mut want_sync = false;
    let mut dl_dir: Option<std::path::PathBuf> = None;
    let mut player_opt: Option<String> = None;
    while let Some(a) = args.next() {
        let mut value = |name: &str| args.next().unwrap_or_else(|| die(&format!("{name} needs a value (see maku -h)")));
        match a.as_str() {
            "-d" | "--dub" => app.mode = "dub".into(),
            "-c" | "--continue" => want_continue = true,
            "-D" | "--download" => want_download = true,
            "-o" | "--output" => dl_dir = Some(value("-o").into()),
            "-w" | "--watchlist" => want_watchlist = true,
            "-f" | "--follow" => want_follow = true,
            "-n" | "--news" => want_news = true,
            "-W" | "--watch-order" => want_order = true,
            "-S" | "--sync" => want_sync = true,
            "-u" | "--update" => update::run(false),
            "-U" | "--update-test" => update::run(true),
            "--delete-history" => {
                state::write("history", &[]);
                info("History deleted.");
                return;
            }
            "-e" | "--episode" => start_ep = Some(value("-e").parse().unwrap_or_else(|_| die("-e needs an episode number"))),
            "-q" | "--quality" => app.quality = value("-q"),
            "-s" | "--sub-lang" => app.sub_lang = value("-s"),
            "-p" | "--player" => player_opt = Some(value("-p")),
            "-V" | "--version" => {
                println!("{VERSION}");
                return;
            }
            "-h" | "--help" => {
                usage();
                return;
            }
            s if s.starts_with('-') && s.len() > 1 => die(&format!("Unknown option: {s} (see maku -h)")),
            s => words.push(s.to_string()),
        }
    }
    if let Some(p) = player_opt {
        std::env::set_var("MAKU_PLAYER", p);
    }
    app.player = detect_player();
    state::import_kari();
    if want_sync {
        sync::setup(&mut app.client);
        return;
    }
    sync::auto(&mut app.client);

    if want_download {
        download(&mut app, &words, want_continue, dl_dir);
        return;
    }
    let query = words.join(" ");
    let picked = if want_watchlist && !query.is_empty() {
        menus::watchlist_add(&query);
        sync::auto(&mut app.client);
        return;
    } else if want_watchlist {
        menus::watchlist(&mut app)
    } else if want_follow {
        if query.is_empty() {
            menus::following(&mut app);
        } else {
            menus::follow_search(&mut app, &query);
        }
        sync::auto(&mut app.client);
        return;
    } else if want_order {
        if search_and_pick(&mut app, &query) {
            let a = app.anime.clone().unwrap();
            if let Err(e) = order::show(&mut app.client, a.id, &a.title) {
                die(&e);
            }
        }
        return;
    } else if want_news {
        menus::news_menu(&mut app)
    } else if want_continue {
        menus::continue_picker(&mut app)
    } else if query.is_empty() && start_ep.is_none() {
        menus::start(&mut app)
    } else {
        search_and_pick(&mut app, &query)
            && match start_ep {
                Some(e) => {
                    app.ep = e;
                    true
                }
                None => select_episode(&mut app),
            }
    };
    sync::auto(&mut app.client);
    if !picked {
        return;
    }
    play_and_pause(&mut app);
    after_play_menu(&mut app);
    sync::auto(&mut app.client);
}

/// maku -D ANIME [EPISODES], or maku -c -D [EPISODES]: the episodes are the
/// last word; a title on its own, even a number like "86", is searched.
fn download(app: &mut App, words: &[String], from_history: bool, dir: Option<std::path::PathBuf>) {
    let mut words = words.to_vec();
    let mut spec = String::new();
    if from_history {
        spec = words.join(" ");
        words.clear();
    } else if words.len() >= 2 && download::is_spec(words.last().unwrap()) {
        spec = words.pop().unwrap();
    }
    let picked = if from_history { menus::continue_picker(app) } else { search_and_pick(app, &words.join(" ")) };
    if !picked {
        return;
    }
    if spec.trim().is_empty() {
        let n = ep_count(app);
        let r = if n > 0 { format!("1-{n}") } else { "?".into() };
        spec = ui::prompt(&format!("Episodes to download ({r}; e.g. 3, 1-12, 5- or all): "));
        if spec.trim().is_empty() {
            return;
        }
    }
    let dir = dir.unwrap_or_else(|| download::default_dir(app.player));
    if !download::run(app, &spec, &dir) {
        std::process::exit(1);
    }
}

/// Search (asking for a name when `query` is empty) and let the user pick a
/// result. False when cancelled or nothing was found.
pub fn search_and_pick(app: &mut App, query: &str) -> bool {
    let q = if query.trim().is_empty() { ui::prompt("Search anime: ") } else { query.to_string() };
    let q = q.trim();
    if q.is_empty() {
        return false;
    }
    info(&format!("Searching \"{q}\"..."));
    let results = match source::search(&mut app.client, q) {
        Ok(r) => r,
        Err(e) => {
            state::say(&e.to_string());
            return false;
        }
    };
    if results.is_empty() {
        state::say(&format!("No results for \"{q}\"."));
        return false;
    }
    let labels: Vec<String> = results.iter().map(|a| a.label.clone()).collect();
    match ui::menu("Select anime: ", &labels) {
        Some(i) => {
            app.anime = Some(results[i].clone());
            true
        }
        None => false,
    }
}

fn ep_count(app: &App) -> i64 {
    app.anime.as_ref().map(|a| a.episodes).unwrap_or(0)
}

fn title(app: &App) -> String {
    app.anime.as_ref().map(|a| a.title.clone()).unwrap_or_default()
}

pub fn select_episode(app: &mut App) -> bool {
    let n = ep_count(app);
    let ep = if n <= 0 {
        ui::prompt("Episode count unknown. Episode number: ").trim().parse().ok()
    } else if n == 1 {
        Some(1)
    } else {
        let items: Vec<String> = (1..=n).map(|i| format!("Episode {i}")).collect();
        ui::menu(&format!("Episode (1-{n}): "), &items).map(|i| i as i64 + 1)
    };
    match ep {
        Some(e) if e >= 1 => {
            app.ep = e;
            true
        }
        _ => false,
    }
}

fn update_history(app: &mut App) {
    let Some(a) = &app.anime else { return };
    state::record(&state::Entry { id: a.id, mal_id: a.mal_id, ep: app.ep, count: a.episodes, mode: app.mode.clone(), title: a.title.clone(), time: state::now() });
    sync::auto(&mut app.client);
}

// ---------- playback ----------

fn play_episode(app: &mut App) -> bool {
    let Some(a) = app.anime.clone() else { return false };
    step(&format!("Fetching {} - episode {} ({})...", a.title, app.ep, app.mode));
    let stream = match source::resolve(&mut app.client, a.mal_id, app.ep, &app.mode, &app.sub_lang) {
        Ok(s) => s,
        Err(e) => {
            info(&e);
            return false;
        }
    };
    update_history(app);
    menus::watchlist_started(app);
    let name = format!("{} - Episode {}", a.title, app.ep);
    match app.player {
        Player::Ish | Player::Android => return play_ish(app, &stream),
        Player::Mpv => {
            let mut c = Command::new("mpv");
            c.arg(format!("--force-media-title={name}"))
                .arg(format!("--referrer={}", stream.referer))
                .arg(format!("--user-agent={}", http::AGENT));
            if let Some(s) = &stream.sub_url {
                c.arg(format!("--sub-file={s}"));
            }
            spawn_player(c.arg(&stream.url), "mpv");
        }
        Player::Vlc => {
            let mut c = Command::new(ui::find_vlc().unwrap_or_else(|| "vlc".into()));
            c.arg("--play-and-exit")
                .arg(format!("--meta-title={name}"))
                .arg(format!("--http-referrer={}", stream.referer))
                .arg(format!("--http-user-agent={}", http::AGENT));
            if let Some(s) = &stream.sub_url {
                c.arg(format!("--sub-file={s}"));
            }
            spawn_player(c.arg(&stream.url), "vlc");
        }
        Player::Link => {
            println!(
                "Title:     {name} ({})\nStream:    {}\nReferer:   {}\nSubtitles: {}",
                app.mode,
                stream.url,
                stream.referer,
                stream.sub_url.as_deref().unwrap_or("none")
            );
        }
    }
    true
}

fn spawn_player(c: &mut Command, name: &str) {
    if let Err(e) = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        info(&format!("Could not start {name}: {e}"));
    }
}

/// Fetch the media playlist of a stream in the chosen quality: (text, its URL).
pub fn load_media(c: &mut Client, stream: &source::Stream, quality: &str) -> Result<(String, String), String> {
    step("Loading playlist...");
    let mut get = |url: &str| -> Result<String, String> {
        c.get_ok(url, &[("Referer", &stream.referer)]).map(|r| r.text()).map_err(|e| format!("Could not fetch the playlist ({e})."))
    };
    let mut url = stream.url.clone();
    let mut media = get(&url)?;
    if !media.contains("#EXTM3U") {
        return Err("The stream did not return a playlist.".into());
    }
    if media.contains("#EXT-X-STREAM-INF") {
        let v = hls::pick_variant(&media, quality).ok_or("The playlist has no video variants.")?;
        url = http::join(&url, &v);
        media = get(&url)?;
    }
    Ok((media, url))
}

/// iPad/iPhone: play through the local proxy and show a link that opens VLC.
/// Android: hand the local stream to a video app. Android asks which app
/// (mpv or VLC) the first time; "Always" makes it the default.
fn open_android(app: &mut App, url: &str) -> bool {
    if !app.keepalive {
        app.keepalive = true;
        // keeps Termux (and the proxy) running while the video app is in front
        if ui::has("termux-wake-lock") {
            let _ = Command::new("termux-wake-lock").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        }
    }
    let opened = Command::new("am")
        .args(["start", "-a", "android.intent.action.VIEW", "-t", "video/*", "-d", url])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if opened {
        eprintln!("\n\x1b[1;32mOpening the episode in your video app...\x1b[0m");
    } else {
        eprintln!("\n\x1b[1;33mCould not open a video app. Install mpv (or VLC) from the Play Store, or open this\nlink in it (mpv: + > Open URL, VLC: More > New stream):\x1b[0m\n{url}");
    }
    eprintln!(
        "\x1b[2m{} - Episode {}/{} ({})\nKeep Termux open in the background while you watch.\x1b[0m",
        title(app),
        app.ep,
        ep_count(app),
        app.mode
    );
    ui::pause("When you're done watching, come back and press Enter for the menu.");
    true
}

fn play_ish(app: &mut App, stream: &source::Stream) -> bool {
    if app.proxy.is_none() {
        match proxy::Proxy::start(app.port, Some(state::cache_dir().join("proxy.log"))) {
            Ok(p) => app.proxy = Some(p),
            Err(e) => {
                info(&format!("Local proxy failed to start: {e}"));
                return false;
            }
        }
    }
    let proxy = app.proxy.as_mut().unwrap();
    proxy.stop();
    let id = proxy.new_id();

    let (media, playlist_url) = match load_media(&mut app.client, stream, &app.quality) {
        Ok(m) => m,
        Err(e) => {
            info(&e);
            return false;
        }
    };
    let (local, urls) = hls::rewrite(&media, &playlist_url, &proxy.segment_prefix(id));
    if urls.is_empty() {
        info("The playlist has no segments.");
        return false;
    }

    let mut sub = None;
    if let Some(s) = &stream.sub_url {
        step("Loading subtitles...");
        match app.client.get_ok(s, &[("Referer", &stream.referer)]) {
            Ok(r) => sub = Some(r.body),
            Err(e) => info(&format!("Subtitles could not be loaded ({e}); the episode plays without them. Try it again for subtitles.")),
        }
    }
    let local_url = format!("{}/{id}.m3u8", proxy.base());
    let local_sub = sub.as_ref().map(|_| format!("{}/{id}.vtt", proxy.base()));
    proxy.play(id, local, urls.clone(), stream.referer.clone(), sub);

    step("Buffering...");
    let t = Instant::now();
    if let Err(e) = proxy.wait_ready(id, 3, Duration::from_secs(120)) {
        let host = urls[0].split('/').nth(2).unwrap_or("?").to_string();
        info(&format!("Could not download the first video segments from {host}: {e}"));
        info("Your network (Wi-Fi or internet provider) may be blocking it. Try another network.");
        return false;
    }
    // fetch the first segment the way VLC will
    let first = format!("{}1.ts", proxy.segment_prefix(id));
    match Client::new().get(&first, &[]) {
        Ok(r) if r.status == 200 && r.body.len() >= 1000 => {
            step(&format!("Ready: first segment {} KB in {:.1}s, buffering ahead in the background.", r.body.len() / 1024, t.elapsed().as_secs_f32()));
        }
        Ok(r) => info(&format!("Warning: the local proxy answered HTTP {} with {} bytes. Try VLC anyway.", r.status, r.body.len())),
        Err(e) => info(&format!("Warning: the local proxy test failed ({e}). Try VLC anyway.")),
    }

    if app.player == Player::Android {
        let url = format!("{}/{id}m.m3u8", proxy.base());
        return open_android(app, &url);
    }
    if !app.keepalive {
        app.keepalive = true;
        start_keepalive();
    }
    let mut x = format!("vlc-x-callback://x-callback-url/stream?url={}", http::uri_encode(&local_url));
    if let Some(s) = &local_sub {
        x.push_str(&format!("&sub={}", http::uri_encode(s)));
    }
    eprintln!(
        "\n\x1b]8;;{x}\x07\x1b[1;32m~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~\n~  Tap here to open in VLC  ~\n~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~\x1b[0m\x1b]8;;\x07"
    );
    eprintln!(
        "\x1b[2m{} - Episode {}/{} ({})\nKeep iSH open in the background while you watch.\x1b[0m",
        title(app),
        app.ep,
        ep_count(app),
        app.mode
    );
    // the menu takes over the screen, so wait here or the link above gets hidden
    ui::pause("After opening VLC, come back and press Enter for the menu.");
    true
}

/// Keep iSH running in the background while VLC plays: reading the location
/// device does that (it needs location permission for iSH).
pub fn start_keepalive() {
    if env("MAKU_NO_KEEPALIVE").is_some() {
        return;
    }
    let path = std::path::Path::new("/dev/location");
    if !path.exists() {
        info("Warning: /dev/location not found, iSH may pause when VLC is open. Update iSH.");
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        use std::io::Read;
        let mut f = match std::fs::File::open("/dev/location") {
            Ok(f) => f,
            Err(_) => {
                let _ = tx.send(());
                return;
            }
        };
        let mut buf = [0u8; 4096];
        loop {
            match f.read(&mut buf) {
                Ok(0) | Err(_) => {
                    let _ = tx.send(());
                    return;
                }
                Ok(_) => {}
            }
        }
    });
    if rx.recv_timeout(Duration::from_secs(1)).is_ok() {
        info("Warning: iSH can't stay awake in the background (location access denied).");
        info("Fix: iOS Settings > iSH > Location > Always (or While Using), then run maku again.");
    }
}

/// Play, and when it fails keep the error visible until Enter is pressed.
fn play_and_pause(app: &mut App) {
    if play_episode(app) {
        menus::offer_follow(app);
    } else {
        ui::pause("Press Enter for the menu.");
    }
}

fn after_play_menu(app: &mut App) {
    loop {
        let n = ep_count(app);
        let mut opts: Vec<(&str, String)> = Vec::new();
        if n <= 0 || app.ep < n {
            opts.push(("next", "next episode".into()));
        }
        opts.push(("replay", format!("replay episode {}", app.ep)));
        if app.ep > 1 {
            opts.push(("previous", "previous episode".into()));
        }
        opts.push(("select", "select episode".into()));
        opts.push(("mode", format!("switch to {}", if app.mode == "sub" { "dub" } else { "sub" })));
        opts.push(("quality", format!("change quality (now: {})", app.quality)));
        opts.push(("search", "search another anime".into()));
        opts.push(("start", "start menu (watchlist, news...)".into()));
        opts.push(("quit", "quit".into()));
        let labels: Vec<String> = opts.iter().map(|o| o.1.clone()).collect();
        let prompt = format!("Playing ep {}/{} of {} ({}): ", app.ep, n, title(app), app.mode);
        let Some(i) = ui::menu(&prompt, &labels) else { break };
        match opts[i].0 {
            "next" => app.ep += 1,
            "replay" => {}
            "previous" => app.ep -= 1,
            "select" => {
                if !select_episode(app) {
                    continue;
                }
            }
            "mode" => app.mode = if app.mode == "sub" { "dub".into() } else { "sub".into() },
            "quality" => {
                let q = ["best", "1080", "720", "480", "360", "worst"];
                let labels: Vec<String> = q.iter().map(|q| if q.parse::<u32>().is_ok() { format!("{q}p") } else { q.to_string() }).collect();
                app.quality = ui::menu("Quality: ", &labels).map(|i| q[i].to_string()).unwrap_or_else(|| "best".into());
            }
            "search" => {
                let prev = app.anime.clone();
                if !search_and_pick(app, "") {
                    app.anime = prev;
                    ui::pause("Press Enter for the menu.");
                    continue;
                }
                if !select_episode(app) {
                    continue;
                }
            }
            "start" => {
                if !menus::start(app) {
                    break;
                }
            }
            _ => break,
        }
        ui::clear();
        play_and_pause(app);
    }
    if let Some(p) = &app.proxy {
        p.stop();
    }
}
