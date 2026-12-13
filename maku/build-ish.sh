#!/bin/sh
# Build maku for iSH (iPad/iPhone): a static 32-bit x86 binary for i586.
#
# iSH emulates x86 and gets SSE2/MMX vector instructions wrong or doesn't
# have them (tested with maku-test 0.4-0.7 on an iPad: wrong SHA-384,
# AES-GCM and ChaCha20 results, illegal instructions in P-256). i586 has no
# SSE at all, and the crypto crates' SIMD backends are switched off as well,
# because they would otherwise still pick SSE2 code at runtime.
#   rustup target add i586-unknown-linux-musl
set -e
cd "$(dirname "$0")"
RUSTFLAGS="--cfg chacha20_backend=\"soft\" --cfg poly1305_backend=\"soft\" --cfg polyval_backend=\"soft\" --cfg aes_backend=\"soft\" --cfg sha2_256_backend=\"soft\" --cfg sha2_512_backend=\"soft\" --cfg curve25519_dalek_backend=\"serial\"" \
    cargo build --release --target i586-unknown-linux-musl
f=target/i586-unknown-linux-musl/release/maku
if command -v objdump >/dev/null; then
    n=$(objdump -d --no-show-raw-insn "$f" | grep -cE '%xmm|%mm[0-7]' || true)
    [ "$n" = 0 ] || { echo "error: $n SSE/MMX instructions in the iSH build"; exit 1; }
fi
ls -l "$f"
