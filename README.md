# maku

**English** | [Español](README.es.md)

Stream anime from the terminal on your **iPad / iPhone** and watch it in **VLC**, on **Android** in the **mpv** app, or on **Windows** and **Linux** in **mpv**. No Mac, no browser, nothing to download unless you want to.

*maku* (幕) is the curtain of a theater, or one act of a play: the curtain rises when an episode starts. It's the successor of isekari, rewritten in Rust, and it's based on the anime part of [kari](https://github.com/dhairya3391/kari) by Dhairya.

```
$ maku frieren
Select anime: Frieren: Beyond Journey's End  (TV, 2023) [28 eps]
Episode (1-28): Episode 1
Ready: first segment 790 KB in 0.4s, buffering ahead in the background.

~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
~  Tap here to open in VLC  ~
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
```

## What you need

**iPad / iPhone:**
- **iSH Shell** (free, App Store)
- **VLC for Mobile** (free, App Store)

**Windows 10/11 (64-bit):** **mpv** (the installer adds it). Optional: `fzf` for nicer menus, `ffmpeg` for downloads as `.mkv`.

**Android (64-bit phones and tablets):**
- **Termux** (free, from [F-Droid](https://f-droid.org/packages/com.termux/); the Play Store version is outdated)
- **mpv** (free, Play Store, by Ilya Zhuravlev), or VLC

**Linux (64-bit):** **mpv**. Optional: `fzf` for nicer menus, `ffmpeg` for downloads as `.mkv`.

macOS is coming.

## Install

Open the section for your device.

<details>
<summary><b>iPad / iPhone (iSH)</b></summary>

Open iSH and paste:

```sh
wget -qO- https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.sh | sh
```

The installer downloads the maku program into `/usr/local/bin` and installs `fzf` for the menus.

</details>

<details>
<summary><b>Android (Termux)</b></summary>

Open Termux and paste:

```sh
pkg update && pkg upgrade
curl -sL https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.sh | sh
```

The installer puts maku into Termux and installs `fzf` for the menus. Episodes open in the **mpv** app (or VLC): the first time, Android asks which app to use, pick it and tap **Always**.

For downloads, allow Termux to use your phone's storage once with `termux-setup-storage`, and install ffmpeg for `.mkv` files with `pkg install ffmpeg`.

If an episode stops while Termux is in the background, set Termux's battery use to **Unrestricted** (Settings › Apps › Termux › Battery).

</details>

<details>
<summary><b>Windows</b></summary>

Everything is installed from the console, no files to download by hand. In PowerShell or Windows Terminal:

```powershell
irm https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.ps1 | iex
```

It installs `maku.exe` in `%LOCALAPPDATA%\Programs\maku` (and adds that folder to your PATH), and, through `winget`, whatever is missing: **mpv** (player), **fzf** (nicer menus) and **ffmpeg** (downloads as `.mkv`). Then open a new terminal window and run `maku`. Works in PowerShell, cmd and Git Bash.

Test version: `$env:MAKU_TEST=1; irm https://raw.githubusercontent.com/AeroDyn4m1c/maku/maku-test-branch/install.ps1 | iex`. To skip the extra programs, set `$env:MAKU_NO_DEPS=1` first.

Your data is in `%LOCALAPPDATA%\maku`.

</details>

<details>
<summary><b>Linux</b></summary>

```sh
curl -sL https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.sh | sh
```

The installer downloads the maku program into `/usr/local/bin` (or `~/.local/bin` when that isn't writable).

</details>

maku is a single program file and needs nothing else.

**Update** with `maku -u`.

**Coming from isekari (kari)?** The first time maku starts, it copies your history, watchlist, following list and news state from kari, so everything is still there.

## Use

```sh
maku                 # start menu (see below)
maku frieren         # search directly
maku -d one piece    # English dub
maku -e 5 frieren    # start at episode 5
maku -c              # continue watching (history)
maku -w dandadan     # add to the watchlist (maku -w alone opens it)
maku -W "my hero academia"  # watch order: seasons, movies, OVAs, spin-offs
maku -f frieren      # follow an anime for news (maku -f alone opens the list)
maku -n              # news about the anime you follow
maku -D frieren 1-12 # download episodes 1-12 (see "Download for offline")
maku -S              # sync with your other devices (see "Sync between devices")
maku -u              # update maku
maku -h              # all options
```

On the iPad / iPhone:

1. Pick the anime and the episode. Type to filter, then tap the item or press Enter.
2. Wait for **"Ready: first segment ..."**. maku checks that the video really comes through before it shows the link.
3. **Tap the green "Tap here to open in VLC" box.** VLC opens and starts playing, with English subtitles in sub mode.
4. When you're done, switch back to iSH and press **Enter**, then choose **next**, **replay**, **previous**, **select**, **switch to dub/sub**, **quality**, **search**, **start menu** or **quit**.

On Windows and Linux the episode opens in mpv directly (VLC is used only when mpv isn't installed), and the same menu appears in the terminal.

### First run on iPad / iPhone: allow location access

The first time you play something, iOS asks whether **iSH** may use your location. Choose **Allow While Using App** (or **Always**).

maku doesn't use your location. Reading it is the standard trick that keeps iSH running in the background, and iSH needs to keep running while you watch (see "How it works"). If you say no, playback stops after a few seconds once VLC is in front.

## Start menu, watchlist and news

`maku` on its own opens the start menu:

```
maku 3.0.0
  1 JUJUTSU KAISEN - next: ep 7/24 (sub)
  2 ONE PIECE - next: ep 1101/1179 (sub)
  w Watchlist (3)
  f Following (4)
  n News (15, 2 new!)
  h All history
Number, letter, or an anime name to search (Enter quits):
```

- **A number** plays the next episode of that anime. The list shows the 5 most recent ones you haven't finished.
- **Type a name** and press Enter to search, the same as `maku <name>`.
- **w, the watchlist:** anime you want to watch. Type a name to add it, `d2` removes entry 2, and a number searches that entry as if you ran `maku <name>`, so you pick the season there. An entry leaves the watchlist once you start watching it.
- **f, following:** when you start the last episode out, maku asks whether to follow that anime. In this list, type a name to search and follow any anime (also ones you watched elsewhere), `a` adds one from your history, and `d2` stops following entry 2.
- **n, news:** checks everything you follow in one request and lists only what's new: new episodes, new seasons, and movies, specials and OVAs. Unwatched seasons stay listed until you watch them or dismiss them. Movies and specials that already existed when you followed the anime don't count as news. If nothing changed, it says "Nothing new." The start menu shows `News (15, 2 new!)` in green only for items you haven't opened News for yet. maku also checks once a day by itself, the first time you open the start menu.
- **h:** your whole history. A number continues that anime, and `d2` deletes entry 2 from the history.

## Sync between devices

Start an episode on the iPad and continue it on the PC. maku keeps your **history, watchlist and following list** the same on every device through a **private gist** (a secret note) in your own GitHub account. Nobody else can see it, and maku talks only to GitHub for this.

On each device, run `maku -S` (or press `s` in the start menu) and follow the steps: create a token at <https://github.com/settings/tokens/new> (a *classic* token with only the **gist** box ticked), paste it, done. The first device creates the gist; the others find it by themselves. After that maku syncs on its own when it starts, when an episode starts and when you leave.

- If both devices changed something, the anime watched most recently wins; lists are merged. Things you remove on one device are removed on the other.
- `maku -S` again syncs right now, or disconnects the device (`d`). The token is stored in maku's data folder, readable only by you on Linux/iSH; to revoke it, delete it at <https://github.com/settings/tokens>.

## Watch order

`maku -W <anime>` searches the anime, then lists its whole franchise by release date: seasons, movies, OVAs, specials and spin-offs.

```
Watch order: My Hero Academia
By release date.
 1. Season    My Hero Academia  (2016, 13 eps)  <- searched
 2. Season    My Hero Academia Season 2  (2017, 25 eps)
 3. OVA       Boku no Hero Academia: Sukue! Kyuujo Kunren!  (2017)
 4. OVA       Boku no Hero Academia: Training of the Dead  (2017)
 5. Season    My Hero Academia Season 3  (2018, 25 eps)
 6. Movie     My Hero Academia: Two Heroes  (2018)
   ...
```

The order is the release order, which is usually the intended watch order. Recaps, crossovers and remakes are left out.

## Download for offline

```sh
maku -D frieren 5        # one episode
maku -D frieren 1-12     # a range
maku -D frieren 13-      # episode 13 to the last one
maku -D -d frieren all   # every episode, dubbed
maku -D frieren          # pick the season, then type which episodes
maku -D                  # asks for the anime, season and episodes
maku -c -D 6-10          # more of an anime from your history
maku -D -o ~/videos frieren 1-3   # save somewhere else
```

You always pick the season (AniList lists each season separately) before maku downloads. The episodes go after the title; if a title itself ends in a number, put it in quotes: `maku -D "mob psycho 100" 3`.

Each episode is saved as `<title> - Episode 05 (sub).mkv`, with the subtitles inside the file. A 24-minute episode is about 250-450 MB. With several episodes, each one is saved while the next one downloads.

**One-time setup on iPad / iPhone: connect VLC's folder to iSH.** Downloads go to `/mnt/vlc`, which maku expects to be VLC's own folder, so they show up straight in VLC's library:

```sh
mkdir -p /mnt/vlc && mount -t ios . /mnt/vlc
```

In the window that opens, pick **On My iPhone** (or **On My iPad**) › **VLC**. iSH may forget this after it restarts; maku tells you when to run the `mount` line again. On Android, downloads go to your phone's **Download/maku** folder (run `termux-setup-storage` once first, maku reminds you); on Linux and Windows to `Downloads/maku`.

**For .mkv files, install ffmpeg once:** `apk add ffmpeg` on iSH (about 100 MB), `pkg install ffmpeg` on Android. Without it, maku saves a `.ts` video with a separate `.vtt` subtitle file next to it. On iSH, ffmpeg needs about 20 seconds per episode.

Downloading needs iSH to keep running, like playing does: keep it open, or allow location access (see above) and switch to other apps. If a download is interrupted, run the same command again: it continues where it stopped, and skips episodes that are already saved.

## How it works

maku follows the anime pipeline of the original kari's AniCine provider:

1. Search **AniList** for the title, which gives the episode count and MAL id.
2. Open the **Megaplay** embed for `MAL id / episode / sub|dub`.
3. Ask Megaplay for the sources and decrypt the AES token, which yields the HLS playlist.
4. Sign the CDN URL (HMAC-SHA256), as kari does.

The stream's CDN refuses any request without a `Referer` header, and VLC for iOS can't send one. On iSH, maku therefore runs a small local server on `127.0.0.1:8642`: VLC plays from it, and maku downloads the video pieces itself (with the header), a little ahead of where VLC is, and keeps them in memory. When VLC asks for a piece that isn't there yet, for example after skipping ahead, the server waits for it instead of answering "not found", because VLC would treat that as the end of the video. That's why iSH has to stay alive in the background while VLC plays.

Android uses the same local server: video apps there can't send the header either. maku opens the episode in the app you chose (mpv or VLC), with the subtitles as a track inside the stream, and keeps Termux awake while you watch.

On Windows and Linux, maku skips the local server and starts mpv directly with the headers (VLC if there is no mpv).

maku is written in Rust and is one self-contained program. The iSH build targets older 32-bit processors (i586) and uses plain-Rust encryption, because iSH's emulator gets some modern processor instructions wrong.

## Settings

Set these as environment variables, e.g. in `~/.profile`:

| Variable | Default | Meaning |
| --- | --- | --- |
| `MAKU_MODE` | `sub` | `sub` or `dub` |
| `MAKU_QUALITY` | `best` | `best`, `worst`, `1080`, `720`, `480`, `360` |
| `MAKU_SUB_LANG` | `English` | subtitle language (`Spanish`, `French`, ...) or `none` |
| `MAKU_PLAYER` | auto | `ish`, `android`, `mpv`, `vlc`, or `link` (just print the stream URL) |
| `MAKU_PORT` | `8642` | local server port (iSH, Android) |
| `MAKU_AHEAD` | `20` | video pieces (a few seconds each) buffered ahead of VLC |
| `MAKU_PARALLEL` | `2` | pieces downloaded at once while streaming |
| `MAKU_DOWNLOAD_DIR` | `/mnt/vlc` on iSH, `Download/maku` on Android | where `-D` saves episodes |
| `MAKU_DL_PARALLEL` | `4` | pieces downloaded at once by `-D` |
| `MAKU_NO_FZF` | | set to use numbered menus instead of fzf |
| `MAKU_NO_CLEAR` | | set to keep the screen from being cleared |
| `MAKU_NO_KEEPALIVE` | | set to skip the location background trick |
| `MAKU_DEBUG` | | set to show how long each step takes |

Your history, watchlist, following list and news are in `~/.local/state/maku/` (Windows: `%LOCALAPPDATA%\maku`).

## Troubleshooting

- **VLC opens but nothing plays / stops after a few seconds.** iSH was suspended. Allow location access for iSH (Settings → iSH → Location → **Always**), and don't force-close iSH while watching. To see what the local server did, run `tail -30 ~/.cache/maku/proxy.log`.
- **Android: the episode stops after a while.** Samsung and other phones close apps in the background to save battery. Set Termux's battery use to **Unrestricted** (Settings › Apps › Termux › Battery).
- **Android: no subtitles.** If maku said "Subtitles could not be loaded", play the episode again. Otherwise tap the subtitles button in the player and pick the track (VLC keeps it off at first).
- **"Could not download the first video segments"**: the video server didn't deliver the start of the episode. Your Wi-Fi or internet provider may be blocking it; try another network.
- **Skipping ahead pauses for a moment.** maku only downloads a little ahead of VLC, so after a skip it first downloads the new part; VLC waits and then continues.
- **"Episode N (dub) is not available"**: that episode has no dub yet. Switch to sub.
- **"The video server asks maku to slow down"**: too many downloads in a short time. maku waits and continues by itself.
- **Slow to start.** Run `MAKU_DEBUG=1 maku frieren` to see which step takes long. Lower quality (`maku -q 720 ...`) also buffers faster.
- **"Local proxy failed to start"**: another program is using the port. Run `MAKU_PORT=8700 maku`.
- **Nothing tappable appears**: update iSH. Older versions don't support terminal links.
- **Search or playback suddenly stops working**: the upstream site probably changed. Run `maku -u` to get the latest fixes.

## Building

```sh
cargo build --release        # this computer
./build-ish.sh               # iSH (needs: rustup target add i586-unknown-linux-musl)
./build-release.sh           # iSH, Linux and Android (arm64) release files into dist/
```

On Windows (rustup + Visual Studio Build Tools): `powershell -File build-windows.ps1`.

## Credits

- [kari](https://github.com/dhairya3391/kari) by Dhairya (MIT), for the provider logic and Megaplay keys maku is ported from.
- [ani-cli](https://github.com/pystardust/ani-cli), for the iSH and VLC approach.

This tool doesn't host any content; it only links to streams that are already public.

## License

MIT. See [LICENSE](LICENSE).
