#!/bin/sh
# maku installer: iPad/iPhone (iSH) and Linux (64-bit PCs).
#   iSH:   wget -qO- https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.sh | sh
#   Linux: curl -sL https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.sh | sh
set -e
repo="${MAKU_REPO:-AeroDyn4m1c/maku}"

# which release file fits this device
case "$(uname -a)" in
    *ish* | *iSH*) asset=maku-ish ish=1 ;;
    *)
        case "$(uname -s)-$(uname -m)" in
            Linux-x86_64) asset=maku-linux-x86_64 ;;
            Linux-i?86) asset=maku-ish ;;
            *) echo "maku has no build for $(uname -s) $(uname -m) yet."; exit 1 ;;
        esac
        ;;
esac

# where to put it: /usr/local/bin when writable (iSH runs as root), else ~/.local/bin
dest="${MAKU_INSTALL_DIR:-}"
if [ -z "$dest" ]; then
    if [ -w /usr/local/bin ] || { [ ! -e /usr/local/bin ] && [ "$(id -u)" = 0 ]; }; then dest=/usr/local/bin
    else dest="$HOME/.local/bin"; fi
fi
mkdir -p "$dest"

url="https://github.com/$repo/releases/latest/download/$asset"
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
    else
        echo "Tip: install fzf for nicer menus (maku uses numbered menus without it)."
    fi
fi
if [ -z "$ish" ] && ! command -v mpv >/dev/null 2>&1; then
    if command -v apt >/dev/null 2>&1; then pm="sudo apt install mpv"
    elif command -v dnf >/dev/null 2>&1; then pm="sudo dnf install mpv"
    elif command -v pacman >/dev/null 2>&1; then pm="sudo pacman -S mpv"
    elif command -v zypper >/dev/null 2>&1; then pm="sudo zypper install mpv"
    else pm="install mpv with your package manager"; fi
    echo "maku plays episodes in mpv. Install it: $pm"
fi
command -v ffmpeg >/dev/null 2>&1 ||
    echo "Optional: install ffmpeg to save downloads as .mkv with subtitles inside (iSH: apk add ffmpeg, about 100 MB)."

case ":$PATH:" in
    *":$dest:"*) ;;
    *) echo "Add $dest to your PATH to run maku from anywhere (e.g. in ~/.profile: export PATH=\"$dest:\$PATH\")." ;;
esac
echo "Done! Run: maku"
