#!/usr/bin/env bash
# One-shot GBA ROM build: Rust (no_std) -> ELF -> dist/ASYLUM7.gba
set -euo pipefail
cd "$(dirname "$0")"

export RUSTUP_HOME=${RUSTUP_HOME:-/home/user/rustup}
export CARGO_HOME=${CARGO_HOME:-/home/user/cargo}
export PATH="$CARGO_HOME/bin:$PATH"

echo "==> Building the GBA target (nightly + build-std=core)"
# Note: thumbv4t-none-eabi ships no prebuilt core, so nightly -Z build-std is required
cargo build --release --bin asylum -Z build-std=core --target thumbv4t-none-eabi

echo "==> ELF -> ROM (custom flattening + cartridge header; system objcopy lacks ARM support)"
mkdir -p dist
python3 tools/elf2gba.py target/thumbv4t-none-eabi/release/asylum dist/ASYLUM7.gba

echo "==> Done: dist/ASYLUM7.gba"
ls -l dist/ASYLUM7.gba
