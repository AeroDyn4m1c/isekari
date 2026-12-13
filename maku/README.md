# maku

The Rust successor of isekari (kari for iSH). Work in progress: **stage 1** of 3.

The command is `maku`. It's based on [kari](https://github.com/dhairya3391/kari) by Dhairya (MIT), whose provider logic and Megaplay keys it ports.

## Stage 1 (3.0.0-alpha.1)

- `maku <anime>`: search AniList, pick the season and episode, play.
- iPad/iPhone (iSH): VLC through a local proxy built into maku (segments are kept in memory), opened with a tappable link.
- Computers: mpv or VLC directly; `-p link` only prints the stream.
- After each episode: next, replay, previous, select, sub/dub, quality, search, quit.
- History is written to `~/.local/state/maku/history` (same format as kari).

Not yet: start menu, watchlist, following, news, watch order, downloads, `-c`, updating, moving kari's data over. kari keeps working meanwhile.

## Try it on iSH

```
curl -sL https://github.com/AeroDyn4m1c/isekari/releases/download/maku-3.0.0-alpha.1/maku-ish -o /usr/local/bin/maku && chmod +x /usr/local/bin/maku
maku frieren
```

## Build

- Computers: `cargo build --release`
- iSH: `./build-ish.sh` (i586, no SSE: iSH's emulator gets vector instructions wrong)

Settings: `MAKU_MODE`, `MAKU_QUALITY`, `MAKU_SUB_LANG`, `MAKU_PLAYER`, `MAKU_PORT` (default 8642), `MAKU_AHEAD` (segments buffered ahead, 20), `MAKU_PARALLEL` (downloads at once, 2), `MAKU_NO_FZF`, `MAKU_NO_CLEAR`, `MAKU_DEBUG`. The proxy log is `~/.cache/maku/proxy.log`.
