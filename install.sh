#!/bin/sh
# maku installer: iPad/iPhone (iSH), Android (Termux) and Linux (64-bit PCs, ARM).
#   iSH:            wget -qO- https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.sh | sh
#   Termux, Linux:  curl -sL https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.sh | sh
# MAKU_TEST=1 installs the newest test version, MAKU_INSTALL_DIR picks the folder.
set -e
repo="${MAKU_REPO:-AeroDyn4m1c/maku}"

# which release file fits this device
termux=
if [ -n "$TERMUX_VERSION" ]; then termux=1; else case "$PREFIX" in *com.termux*) termux=1 ;; esac; fi
case "$termux:$(uname -a)" in
    :*ish* | :*iSH*) asset=maku-ish ish=1 ;;
    *)
        case "$(uname -s)-$(uname -m)" in
            Linux-x86_64) asset=maku-linux-x86_64 ;;
            Linux-aarch64 | Linux-arm64) asset=maku-linux-arm64 ;;
            Linux-i?86) asset=maku-ish ;;
            *) echo "maku has no build for $(uname -s) $(uname -m) yet."; exit 1 ;;
        esac
        ;;
esac

# where to put it: /usr/local/bin when writable (iSH runs as root), else ~/.local/bin
dest="${MAKU_INSTALL_DIR:-}"
[ -z "$dest" ] && [ -n "$termux" ] && dest="$PREFIX/bin"
if [ -z "$dest" ]; then
    if [ -w /usr/local/bin ] || { [ ! -e /usr/local/bin ] && [ "$(id -u)" = 0 ]; }; then dest=/usr/local/bin
    else dest="$HOME/.local/bin"; fi
fi
mkdir -p "$dest"

url="https://github.com/$repo/releases/latest/download/$asset"
if [ -n "$MAKU_TEST" ]; then
    # newest release including test versions (GitHub lists the newest first)
    api="https://api.github.com/repos/$repo/releases?per_page=30"
    if command -v curl >/dev/null 2>&1; then list=$(curl -fsSL "$api"); else list=$(wget -qO- "$api"); fi
    url=$(printf '%s\n' "$list" | grep -o "\"browser_download_url\": *\"[^\"]*/maku-[^\"/]*/$asset\"" | head -n 1 | sed 's/.*: *"//; s/"$//')
    [ -n "$url" ] || { echo "No test version of maku for this device found."; exit 1; }
fi
echo "Downloading maku ($asset)..."
if command -v curl >/dev/null 2>&1; then
    curl -fsSL "$url" -o "$dest/maku.new"
else
    wget -qO "$dest/maku.new" "$url"
fi
[ "$(wc -c <"$dest/maku.new")" -gt 100000 ] || { rm -f "$dest/maku.new"; echo "Download failed."; exit 1; }
chmod +x "$dest/maku.new"
mv -f "$dest/maku.new" "$dest/maku"
echo "Installed $("$dest/maku" -V | sed 's/^/maku /') to $dest/maku"

# nicer menus with fzf (optional); on iSH it's a quick apk install
if ! command -v fzf >/dev/null 2>&1; then
    if [ -n "$ish" ] && command -v apk >/dev/null 2>&1; then
        echo "Installing fzf for the menus..."
        apk add -q fzf >/dev/null 2>&1 || echo "Could not install fzf; maku uses numbered menus instead."
    elif [ -n "$termux" ]; then
        echo "Installing fzf for the menus..."
        pkg install -y fzf >/dev/null 2>&1 || echo "Could not install fzf; maku uses numbered menus instead."
    else
        echo "Tip: install fzf for nicer menus (maku uses numbered menus without it)."
    fi
fi
if [ -n "$termux" ]; then
    echo "Episodes open in a video app: install \"mpv\" (by Ilya Zhuravlev) or VLC from the Play Store."
    echo "The first time, Android asks which app to use: pick it and tap \"Always\"."
elif [ -z "$ish" ] && ! command -v mpv >/dev/null 2>&1; then
    if command -v apt >/dev/null 2>&1; then pm="sudo apt install mpv"
    elif command -v dnf >/dev/null 2>&1; then pm="sudo dnf install mpv"
    elif command -v pacman >/dev/null 2>&1; then pm="sudo pacman -S mpv"
    elif command -v zypper >/dev/null 2>&1; then pm="sudo zypper install mpv"
    else pm="install mpv with your package manager"; fi
    echo "maku plays episodes in mpv. Install it: $pm"
fi
command -v ffmpeg >/dev/null 2>&1 ||
    echo "Optional: install ffmpeg to save downloads as .mkv with subtitles inside (iSH: apk add ffmpeg, about 100 MB; Termux: pkg install ffmpeg)."

case ":$PATH:" in
    *":$dest:"*) ;;
    *) echo "Add $dest to your PATH to run maku from anywhere (e.g. in ~/.profile: export PATH=\"$dest:\$PATH\")." ;;
esac
echo "Done! Run: maku"
