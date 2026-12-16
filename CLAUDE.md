# maku: notes for Claude

Context for working on maku. Read this first; it replaces the long chat history this project grew out of.

## What maku is

A terminal app to stream and download anime, written in Rust. History: **kari** by Dhairya (Go, the original) → **kari for iSH / isekari** (a POSIX shell port by this repo's owner, versions 1.x–2.x, removed from the repo at 3.0) → **maku 3.0** (this Rust rewrite). Command: `maku`. Repo: `AeroDyn4m1c/maku`. Keep crediting Dhairya's kari (MIT notice in LICENSE and README credits): the provider logic and Megaplay keys are ported from it.

Pipeline: AniList search (episode count, MAL id) → Megaplay embed `stream/mal/{mal}/{ep}/{sub|dub}` → `getSources` → AES-256-CBC decrypt of `enc` → HLS URL → HMAC-SHA256 CDN token (24 h) → play or download. The CDN needs a `Referer` header.

## Platforms and priorities

Done: **iPad/iPhone via iSH** (main device of the owner, VLC for playback) and **Linux x86_64**.
Next, in this order (owner's choice): **Windows** (console: Windows Terminal / PowerShell / cmd, also Git Bash) → **macOS / Linux** polish → **Android (Termux)**, for friends of the owner. Planned later: optional sync through a private GitHub gist (token per device), cover images in search results and banners (iSH renders iTerm2 inline images), an AUR package (`maku-bin`; names were free).

Test devices of the owner: iPad (iSH), a Windows PC, a Samsung Android phone; a MacBook is planned.

## Code map (src/)

- `main.rs`: options, flow, players (ish/mpv/vlc/link), iSH playback with the "Tap here to open in VLC" link (vlc-x-callback), after-episode menu, `load_media`, keepalive (`/dev/location`).
- `dns.rs`: own DNS lookup (UDP, A records) used when `/etc/resolv.conf` is missing, i.e. on Android, where the static musl build can't resolve otherwise; servers from `$PREFIX/etc/resolv.conf`, then 1.1.1.1, 8.8.8.8. `MAKU_OWN_DNS=1` forces it (test on Linux by bind-mounting /dev/null over /etc/resolv.conf in `unshare -rm`).
- `http.rs`: own HTTP/1.1 client over rustls + **rustls-rustcrypto** (plain-Rust crypto on every platform), keep-alive per host, redirects, chunked. Timeouts via non-blocking sockets + `poll()` on Unix (see iSH notes), socket timeouts on Windows.
- `source.rs`: AniList and Megaplay (keys, decrypt, CDN signing, subtitles).
- `hls.rs`: variant choice, playlist rewrite for the proxy, segment list.
- **Android (Termux)**: `Player::Android` (detected by `TERMUX_VERSION`/`ANDROID_ROOT`/`/system/bin/app_process`) reuses the iSH proxy path, then `am start -a android.intent.action.VIEW -t video/* -d http://127.0.0.1:PORT/{id}m.m3u8` (Android's app chooser: mpv-android or VLC) and `termux-wake-lock`. `{id}m.m3u8` is a master playlist carrying the subtitles as a WebVTT track (`{id}s.m3u8` → `{id}.vtt`), because Android video apps can't be handed a subtitle file; tested with desktop mpv (track on by default, timing right) and cvlc (track found, off by default). Downloads default to `~/storage/downloads/maku` (needs `termux-setup-storage`). Asset `maku-linux-arm64` (aarch64 musl, linked with rust-lld, no NDK), also fine for ARM Linux.
- `proxy.rs`: local server for VLC on iSH (segments kept in memory, 2 prefetch workers, follows seeks, **waits instead of answering 404**: VLC treats 404 as the end).
- `download.rs`: `-D`, 4 parallel workers, resume from `~/.cache/maku/dl`, 429 backoff (15→120 s, max 900 s, then 1 worker), `.mkv` through ffmpeg stdin, else `.ts` + `.vtt`; each episode is saved in the background while the next downloads.
- `menus.rs`, `news.rs`, `order.rs`, `state.rs`: start menu, watchlist, following, news, history, watch order (`-W`), saved data.
- `sync.rs`: `maku -S` / start menu `s`. Syncs history, watchlist, following through a secret gist (description "maku sync…", classic token with `gist` scope in `sync_token`, gist id in `sync_gist`). Per file it compares local, remote and the copy from the last sync (`.sync-base-*`): one side changed → take it (deletions travel); both → merge (history per anime id, newest `time` wins; lists union). History lines have an optional 7th field, the unix time. `MAKU_SYNC_API` points to a mock server for tests. Runs at start, when an episode starts, and at exit; failures are one line, never fatal.
- `update.rs`: `-u` newest stable / `-U` newest prerelease, from GitHub releases tagged `maku-*`, picks the highest version; assets `maku-ish`, `maku-linux-x86_64`, `maku-linux-arm64`, `maku-windows-x86_64.exe`, planned `maku-macos-arm64`, `maku-macos-x86_64`.

Saved data (`~/.local/state/maku/`) uses kari's plain-text formats (history: `anilist_id\tmal_id\tep\tcount\tmode\ttitle`, newest first). On first start maku imports `~/.local/state/kari/`. Lines that aren't UTF-8 are read as Latin-1.

## iSH rules (hard-won, don't undo)

- Build with `./build-ish.sh`: target **i586-unknown-linux-musl** with the crypto crates' **soft backends** (RUSTFLAGS cfgs). iSH's x86 emulator computes SSE2/MMX wrong or lacks it; the script fails if any `%xmm`/`%mm` instruction appears. No `ring`.
- iSH rejects `SO_RCVTIMEO`/`SO_SNDTIMEO` (EINVAL): never set socket timeouts on Linux/x86 (ureq can't be used).
- iSH lacks syscall 267 `clock_nanosleep` (App Store iSH kills the process: "Bad system call"). **Never call `std::thread::sleep`; use `ui::sleep`** (raw `nanosleep`). Check new syscalls with gdb `catch syscall` against ish-app/ish `kernel/calls.c`.
- Starting processes is cheap on iSH; CPU work is expensive (ffmpeg remux of one episode ≈ 20 s, not fixable in maku).

## Owner's preferences

- **Ask before every `git push`** (and before releases, deleting releases/branches, anything on GitHub). Commit freely. One yes covers one push.
- **Keep "Press Enter for the menu"** after an episode starts or fails: the menu must never hide the VLC link or an error.
- The screen clears between menus and before each episode (`MAKU_NO_CLEAR` turns it off); messages said before a clear are repeated after it (`state::say`).
- Explanations in plain language; the owner tests on real devices and reports back.
- **Two READMEs, kept in sync:** `README.md` (English) and `README.es.md` (Spanish, for the owner's friends), switch link at the top. When adding platforms, give each platform a collapsible `<details><summary>` section (like ani-cli's README) so readers only open theirs.

- **mpv is the main player on every platform except iSH** (VLC there, no other app exists on iOS). VLC is only a fallback when mpv is missing. Installers add mpv (`install.ps1`: winget `shinchiro.mpv`; `install.sh`: prints the apt/dnf/pacman command).
- **Everything installable from the console** (one-liners, no manual downloads). Windows: `install.ps1` (also installs fzf and ffmpeg via winget; `MAKU_TEST=1` for the newest prerelease, `MAKU_NO_DEPS`, `MAKU_NO_PATH`, `MAKU_INSTALL_DIR`).
- README dropdowns (`<details>`) are wanted **only in the Install section** (one per platform); everything else stays generic with platform differences inline.

## Workflow

- `main` = released code. **`maku-test-branch`** = work in progress for testing; test builds are published as GitHub **prereleases** `maku-<version>` (e.g. `3.1.0-alpha.1`) and installed with `maku -U`; `maku -u` goes back to stable. GitHub caches the releases list ~60 s.
- `./build-release.sh` runs the tests and writes `dist/maku-ish`, `dist/maku-linux-x86_64` and `dist/maku-linux-arm64`. `install.sh` handles Termux (installs to `$PREFIX/bin`, `pkg install fzf`) and `MAKU_TEST=1` (newest prerelease). Release: bump `Cargo.toml` version, build, merge to `main`, `gh release create maku-X.Y.Z dist/* --latest`.
- `install.sh` (iSH via `wget`, Linux via `curl`) downloads `releases/latest/download/<asset>`.
- **AUR `maku-bin`** (prepared in `aur/maku-bin/`, not yet published; names `maku`, `maku-bin`, `maku-git` were free on 2026-12-15, the AUR has no reservations, a name is taken by the first push). Follows **stable** releases only. After each stable release: in `aur/maku-bin/` set `pkgver`, `pkgrel=1`, run `updpkgsums` and `makepkg --printsrcinfo > .SRCINFO`, test with `makepkg -f`, then push to `ssh://aur@aur.archlinux.org/maku-bin.git` (owner's AUR account; ask first). `maku -u/-U` refuses when the exe is under `/usr` and points to `yay -Syu maku-bin`.
- Testing without a device: `MAKU_PLAYER=link` prints the stream; `MAKU_PLAYER=ish` on Linux runs the proxy path (check with ffmpeg or cvlc against the local URL); `MAKU_NO_FZF=1 MAKU_NO_CLEAR=1` and `script -qec` for scripted input; use a scratch `XDG_STATE_HOME`. Heavy test downloads get the PC rate-limited by the CDN (HTTP 429) for a while.

## Windows (in progress, tested on the owner's PC)

Done in 3.1.0-alpha.1: builds natively (MSVC), data in `%LOCALAPPDATA%\maku` (cache `…\maku\cache`; `USERPROFILE` beats `HOME` so Git Bash and PowerShell agree), `ui::find_vlc` (Program Files; VLC is only the fallback, mpv is the main player on every platform except iSH; `install.ps1` installs `shinchiro.mpv` via winget), local date via `GetLocalTime`, `install.ps1`, `build-windows.ps1` (writes `dist/maku-windows-x86_64.exe`; Windows builds are made on Windows, then uploaded with the other assets). Still to verify on the PC: real mpv/VLC playback, fzf menus in Windows Terminal, `-D` with ffmpeg, `maku -u` replacing the running exe.

Original plan, kept for reference:

- Build natively on Windows: `rustup` + `x86_64-pc-windows-msvc` (needs Visual Studio Build Tools) or `x86_64-pc-windows-gnu`. Asset name `maku-windows-x86_64.exe`; `update.rs` already renames the running exe away before replacing it.
- To check/decide: data folders (currently `%USERPROFILE%\.local\state\maku`; maybe `%LOCALAPPDATA%\maku`), player lookup (mpv on PATH; VLC usually at `C:\Program Files\VideoLAN\VLC\vlc.exe`, not on PATH), `ui::read_line` (no `/dev/tty`; stdin fallback), fzf on Windows, ANSI colors (enabled in `ui::init`), ffmpeg via `winget install ffmpeg`, an installer (`install.ps1` for PowerShell), unsigned-exe SmartScreen warning, file names (Windows forbids `:*?"<>|`, already replaced by `safe_name`).
- The proxy is not needed on desktop (mpv/VLC send the Referer themselves).

## State at 2026-12-15 and handoff to a Linux session

Branch `maku-test-branch` (version 3.1.0-alpha.1, prerelease `maku-3.1.0-alpha.1` holds `maku-ish`, `maku-linux-x86_64` (built 2026-12-15 on Linux) and an older `maku-windows-x86_64.exe`). `main` is still 3.0.0. Done and tested on the owner's Windows PC: Windows port (see above), sync (`src/sync.rs`, see the code map), mpv-first, console installer. Sync was tested against a local mock of the gist API (two scratch state dirs as two devices; see "Testing sync"), and on 2026-12-15 **with a real token between iPad (iSH) and Linux, both ways: works** (owner confirmed). Also confirmed on Windows (2026-12-15): sync works between Windows, Linux and iSH.

**To do next, from Linux (in this order):**
1. `git fetch && git checkout maku-test-branch && git pull --ff-only`, `cargo test --release` (22 tests must pass: they include the sync merge rules).
2. Build the Linux and iSH files with `./build-release.sh` (the Windows PC can't: no WSL/Docker). Check `build-ish.sh` still finds no `%xmm`/`%mm` instructions with the new code. `sync.rs` uses only the existing HTTP client, serde_json and std, so it should build with the soft crypto backends; the sync request path (TLS to api.github.com) must still be tried on a real iPad.
3. ~~Done 2026-12-15.~~ Upload the files to the existing prerelease (this needs the owner's yes, as every GitHub action): `gh release upload maku-3.1.0-alpha.1 dist/maku-ish dist/maku-linux-x86_64`. The Windows exe in that release is older than the latest commits (mpv-first); rebuild it on Windows with `build-windows.ps1` and re-upload with `--clobber` before announcing a final test.
4. ~~Done 2026-12-15 for iPad ↔ Linux; Windows still to try.~~ Real sync test with the owner: iPad (`maku -U`, then `maku -S`) and PC or Linux (`maku -S`), same GitHub account, classic token with only the `gist` scope. Watch an episode on one device, open the start menu on the other: it should offer the next episode. Check that removing a watchlist entry on one device removes it on the other, and that a failed network leaves one line, not a crash.
**Next on the Windows PC (written 2026-12-15 by the Linux session; the owner asked the Windows Claude to do this):**
- a. `git pull --ff-only`, then `powershell -File build-windows.ps1` (runs the tests, writes `dist\maku-windows-x86_64.exe`).
- b. Replace the old exe in the prerelease (it predates the mpv-first commit). The owner already said yes to this upload: `gh release upload maku-3.1.0-alpha.1 dist\maku-windows-x86_64.exe --clobber`.
- c. Install it on the PC. **`maku -U` won't do it**: same version number (3.1.0-alpha.1) → "already up to date". Instead copy `dist\maku-windows-x86_64.exe` over the installed `maku.exe` (find it with `Get-Command maku`), or rerun the installer with `$env:MAKU_TEST=1`. Next time changes go out, bump to `3.1.0-alpha.2` so `maku -U` works everywhere.
- d. With the owner: `maku -S` with the real token on Windows (should say "Found your sync gist from another device"), then the open Windows checks (mpv playback, fzf menus in Windows Terminal, `-D` with ffmpeg, `maku -u` replacing the running exe).

5. Idea, not started: a GitHub Actions workflow that builds all three files on a tag, so releases don't depend on which PC the owner has.

**Testing sync without a token:** `MAKU_SYNC_API=http://127.0.0.1:PORT` points maku to a mock server (GET `/gists?...`, GET/PATCH `/gists/ID`, POST `/gists`, `Authorization: Bearer tok`; a ~40-line Python `http.server` is enough). Run two copies with different `XDG_STATE_HOME` folders, one `maku -S` each (the token is read from stdin), then edit `history` / `watchlist` on one side and run `maku -S` (Enter) on both. Sync state per device: `sync_token`, `sync_gist`, `.sync-base-history|watchlist|following` in maku's data folder.

**Sync rules to keep:** never print the token; sync failures never stop maku; the history line stays kari-compatible (the unix time is an optional 7th field); a file that was never synced here is merged, never overwritten.

**Line endings:** `.gitattributes` forces LF, so Windows and Linux don't produce phantom diffs ("CRLF will be replaced by LF" warnings on Windows are harmless).

**Git hygiene across machines:** only one machine edits at a time. Before starting: `git pull --ff-only`. Before switching machine: commit, and push once the owner says yes. If `pull --ff-only` refuses, the two machines diverged: stop and ask, don't merge blindly.

## Windows results and handoff to Android on Linux (2026-12-15)

Windows is verified on the owner's PC with the 3.1.0-alpha.1 exe (prerelease asset replaced with the mpv-first build): mpv playback, `-D` with ffmpeg (up to 100 MB/s, correct file type), sync with the real token between Windows, Linux and iSH. Not testable until a newer version exists: `maku -U`/`-u` replacing the running exe (bump to `3.1.0-alpha.2` with the next change). `maku -u` says "No stable maku release yet" on Windows because stable 3.0.0 has no Windows asset; it goes away with 3.1.0.

**Next: Android (Termux), done on Linux** (owner's choice). Ideas: cross-compile `aarch64-unknown-linux-musl` (crypto is plain Rust, should need no NDK; fallback: build in Termux with `pkg install rust`), new asset `maku-android-arm64`, teach `install.sh` and `update.rs` to pick it on aarch64/Termux, Termux install section (EN+ES READMEs), player via `pkg install mpv` or mpv-android/`termux-open`. The owner tests on a Samsung phone. Before starting: `git pull --ff-only`.

## Android work (2026-12-16, Linux session)

Version **3.1.0-alpha.2** on `maku-test-branch`: Android support as described in the code map (Player::Android, dns.rs, master playlist with subtitles, arm64 build, install.sh for Termux). Tested on Linux only (Android path with `MAKU_PLAYER=android`, own DNS with hidden resolv.conf). **Tested on the owner's Samsung A55 (2026-12-16): installs and plays; subtitles show in mpv-android** (missing once on the first try, then fine without changes; likely a failed subtitle download, which now prints a message). Termux from F-Droid or GitHub, not the old Play Store one. Still to check there: subtitles in VLC, playback continues with Termux in the background, `-D` into Download/maku, `maku -S`. READMEs (EN+ES) still need a Termux install section once the phone steps are confirmed. Launch of 3.1.0 stable afterwards needs a Windows exe built with version 3.1.0 (on the PC).

## Launch of 3.1.0 (prepared 2026-12-16, Linux session)

Version **3.1.0** (Cargo.toml) on `maku-test-branch`, READMEs (EN+ES) have the Android/Termux section. Download and sync confirmed on the A55; long background playback is left to the owner's friends.

Launch order (each GitHub step needs the owner's yes):
1. Linux: push `maku-test-branch`, fast-forward `main` to it and push `main`, create a **draft** release `maku-3.1.0` with `dist/maku-ish`, `dist/maku-linux-x86_64`, `dist/maku-linux-arm64`.
2. **Windows PC:** `git checkout main && git pull --ff-only`, `powershell -File build-windows.ps1` (must print version 3.1.0), `gh release upload maku-3.1.0 dist\maku-windows-x86_64.exe`, then publish it: `gh release edit maku-3.1.0 --draft=false --latest`. Check: `maku -u` on the PC goes from 3.1.0-alpha.1 to 3.1.0 (first real test of the exe replacing itself).
3. Then on any machine: `maku -u` on iPad/Linux/phone, and the AUR package can be bumped to 3.1.0 (see AUR notes) once the owner has an AUR account.
Between steps 1 and 2, `install.sh` on main points to releases/latest = 3.0.0, which has no Android file: publish soon after merging.

**Launched 2026-12-16:** `maku-3.1.0` is published as latest with all four files (Windows exe built on the PC, 23 tests passed). `maku -u` on the PC updated 3.1.0-alpha.1 → 3.1.0, replacing its own exe (leaves `maku.old` beside it). Still open from step 3: `maku -u` on iPad/Linux/phone, and the AUR package once the owner has an AUR account.
