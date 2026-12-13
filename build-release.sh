#!/bin/sh
# Build the release files into dist/:
#   maku-ish            iPad/iPhone (iSH): static i586, see build-ish.sh
#   maku-linux-x86_64   Linux on 64-bit PCs: static musl, runs on any distro
#   rustup target add i586-unknown-linux-musl x86_64-unknown-linux-musl
set -e
cd "$(dirname "$0")"
cargo test --release --quiet
./build-ish.sh
cargo build --release --target x86_64-unknown-linux-musl
mkdir -p dist
cp target/i586-unknown-linux-musl/release/maku dist/maku-ish
cp target/x86_64-unknown-linux-musl/release/maku dist/maku-linux-x86_64
ls -l dist
