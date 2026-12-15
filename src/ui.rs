//! Terminal output and input: messages, prompts, menus (fzf when installed,
//! otherwise a numbered list), clearing the screen.

use std::io::{self, BufRead, Write};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Instant;

fn start() -> Instant {
    static T: OnceLock<Instant> = OnceLock::new();
    *T.get_or_init(Instant::now)
}

pub fn init() {
    start();
    #[cfg(windows)]
    enable_ansi();
}

/// Wait for `d`. Rust's own sleep uses clock_nanosleep, which iSH doesn't
/// have (the App Store build stops the program: "Bad system call"), so on
/// 32-bit x86 Linux the old nanosleep system call is used directly.
pub fn sleep(d: std::time::Duration) {
    #[cfg(all(target_os = "linux", target_arch = "x86"))]
    {
        // 32-bit timespec: the time64 one in the libc crate doesn't fit this call
        let mut req: [i32; 2] = [d.as_secs().min(i32::MAX as u64) as i32, d.subsec_nanos() as i32];
        loop {
            let mut rem: [i32; 2] = [0, 0];
            let r = unsafe { libc::syscall(libc::SYS_nanosleep, req.as_ptr(), rem.as_mut_ptr()) };
            if r == 0 || std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                return;
            }
            req = rem;
        }
    }
    #[cfg(not(all(target_os = "linux", target_arch = "x86")))]
    std::thread::sleep(d);
}

/// A message in magenta, on stderr (stdout stays clean).
pub fn info(msg: &str) {
    eprintln!("\x1b[1;35m{msg}\x1b[0m");
}

/// A progress step; with MAKU_DEBUG set it shows the seconds since start.
pub fn step(msg: &str) {
    if std::env::var_os("MAKU_DEBUG").is_some() {
        info(&format!("[+{:.1}s] {msg}", start().elapsed().as_secs_f32()));
    } else {
        info(msg);
    }
}

pub fn die(msg: &str) -> ! {
    eprintln!("\x1b[1;31m{msg}\x1b[0m");
    std::process::exit(1)
}

/// Read one line typed by the user (from the terminal even if stdin is a pipe).
pub fn read_line() -> Option<String> {
    let mut s = String::new();
    #[cfg(unix)]
    {
        if let Ok(tty) = std::fs::File::open("/dev/tty") {
            let mut r = io::BufReader::new(tty);
            return match r.read_line(&mut s) {
                Ok(0) | Err(_) => None,
                Ok(_) => Some(s.trim_end_matches(['\r', '\n']).to_string()),
            };
        }
    }
    match io::stdin().lock().read_line(&mut s) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(s.trim_end_matches(['\r', '\n']).to_string()),
    }
}

/// Ask a question in yellow and return the answer (empty when nothing was typed).
pub fn prompt(q: &str) -> String {
    eprint!("\x1b[1;33m{q}\x1b[0m");
    let _ = io::stderr().flush();
    read_line().unwrap_or_default()
}

pub fn pause(msg: &str) {
    eprint!("\x1b[1;33m{msg}\x1b[0m");
    let _ = io::stderr().flush();
    let _ = read_line();
}

/// Clear the screen and scrollback (MAKU_NO_CLEAR turns it off).
pub fn clear() {
    if std::env::var_os("MAKU_NO_CLEAR").is_none() {
        eprint!("\x1b[H\x1b[2J\x1b[3J");
        let _ = io::stderr().flush();
    }
}

/// Whether a program is on the PATH.
pub fn has(cmd: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else { return false };
    std::env::split_paths(&path).any(|d| {
        let p = d.join(cmd);
        p.is_file() || (cfg!(windows) && d.join(format!("{cmd}.exe")).is_file())
    })
}

/// VLC's program: on the PATH, or (Windows, where the installer doesn't add
/// it) in Program Files.
pub fn find_vlc() -> Option<std::path::PathBuf> {
    if has("vlc") {
        return Some("vlc".into());
    }
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(base) = std::env::var_os(var) {
                for sub in ["VideoLAN\\VLC\\vlc.exe", "Programs\\VideoLAN\\VLC\\vlc.exe"] {
                    let p = std::path::Path::new(&base).join(sub);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

fn use_fzf() -> bool {
    static FZF: OnceLock<bool> = OnceLock::new();
    *FZF.get_or_init(|| std::env::var_os("MAKU_NO_FZF").is_none() && has("fzf"))
}

/// Let the user pick one of `items`; returns its index, or None when cancelled.
pub fn menu(prompt_text: &str, items: &[String]) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    if use_fzf() {
        if let Some(r) = fzf(prompt_text, items) {
            return r;
        }
    }
    for (i, it) in items.iter().enumerate() {
        eprintln!("\x1b[1;36m{:3}\x1b[0m {it}", i + 1);
    }
    let a = prompt(prompt_text);
    let n: usize = a.trim().parse().ok()?;
    (1..=items.len()).contains(&n).then(|| n - 1)
}

/// Some(Some(i)) picked, Some(None) cancelled, None when fzf couldn't run.
fn fzf(prompt_text: &str, items: &[String]) -> Option<Option<usize>> {
    let mut child = Command::new("fzf")
        .args(["--reverse", "--cycle", "--delimiter", "\t", "--with-nth", "2..", "--prompt", prompt_text])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    {
        let mut w = child.stdin.take()?;
        let mut list = String::new();
        for (i, it) in items.iter().enumerate() {
            list.push_str(&format!("{i}\t{}\n", it.replace(['\t', '\n'], " ")));
        }
        let _ = w.write_all(list.as_bytes());
    }
    let out = child.wait_with_output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    Some(s.split('\t').next().and_then(|n| n.trim().parse().ok()))
}

#[cfg(windows)]
fn enable_ansi() {
    // Windows 10+ consoles understand colors once virtual terminal processing is on
    extern "system" {
        fn GetStdHandle(n: u32) -> *mut core::ffi::c_void;
        fn GetConsoleMode(h: *mut core::ffi::c_void, m: *mut u32) -> i32;
        fn SetConsoleMode(h: *mut core::ffi::c_void, m: u32) -> i32;
    }
    for n in [-11i32 as u32, -12i32 as u32] {
        unsafe {
            let h = GetStdHandle(n);
            let mut m = 0;
            if GetConsoleMode(h, &mut m) != 0 {
                SetConsoleMode(h, m | 0x0004);
            }
        }
    }
}
