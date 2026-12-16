#!/bin/sh
# Build the release files into dist/:
#   maku-ish            iPad/iPhone (iSH): static i586, see build-ish.sh
#   maku-linux-x86_64   Linux on 64-bit PCs: static musl, runs on any distro
#   maku-linux-arm64    Android (Termux) and ARM Linux: static musl, own DNS lookup (src/dns.rs)
#   rustup target add i586-unknown-linux-musl x86_64-unknown-linux-musl aarch64-unknown-linux-musl
set -e
cd "$(dirname "$0")"
cargo test --release --quiet
./build-ish.sh
cargo build --release --target x86_64-unknown-linux-musl
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld cargo build --release --target aarch64-unknown-linux-musl
mkdir -p dist
cp target/i586-unknown-linux-musl/release/maku dist/maku-ish
cp target/x86_64-unknown-linux-musl/release/maku dist/maku-linux-x86_64
cp target/aarch64-unknown-linux-musl/release/maku dist/maku-linux-arm64
ls -l dist
