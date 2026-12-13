# maku

The Rust successor of isekari (kari for iSH). Work in progress: **stage 2** of 3.

The command is `maku`. It's based on [kari](https://github.com/dhairya3391/kari) by Dhairya (MIT), whose provider logic and Megaplay keys it ports.

## What works (3.0.0-alpha.2)

- `maku` on its own opens the **start menu**: continue watching (a number), watchlist (w), following (f), news (n), history (h), or type a name to search. Enter quits.
- `maku <anime>`: search AniList, pick the season and episode, play.
- `maku -c` continue from history, `-w [NAME]` watchlist, `-f [NAME]` follow, `-n` news, `-W NAME` watch order, `--delete-history`.
- `maku -u` updates to the newest stable maku, `maku -U` to the newest test version.
- iPad/iPhone (iSH): VLC through a local proxy built into maku (segments are kept in memory), opened with a tappable link.
- Computers: mpv or VLC directly; `-p link` only prints the stream.
- After each episode: next, replay, previous, select, sub/dub, quality, search, start menu, quit.
- The first time maku starts, it **copies** kari's history, watchlist, following list and news state (kari keeps working).
- Saved data is in `~/.local/state/maku/`, in the same formats as kari.

Not yet (stage 3): downloads.

## Try it on iSH

```
curl -sL https://github.com/AeroDyn4m1c/isekari/releases/download/maku-3.0.0-alpha.2/maku-ish -o /usr/local/bin/maku && chmod +x /usr/local/bin/maku
maku frieren
```

After that, `maku -U` installs newer test versions.

## Build

- Computers: `cargo build --release`
- iSH: `./build-ish.sh` (i586, no SSE: iSH's emulator gets vector instructions wrong)

Settings: `MAKU_MODE`, `MAKU_QUALITY`, `MAKU_SUB_LANG`, `MAKU_PLAYER`, `MAKU_PORT` (default 8642), `MAKU_AHEAD` (segments buffered ahead, 20), `MAKU_PARALLEL` (downloads at once, 2), `MAKU_NO_FZF`, `MAKU_NO_CLEAR`, `MAKU_DEBUG`. The proxy log is `~/.cache/maku/proxy.log`.
