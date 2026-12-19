#!/bin/sh
# Build the Gatefold binary for the Raspberry Pi (aarch64, glibc 2.41).
# Needs: rustup target add aarch64-unknown-linux-gnu, and zig 0.15
# (GATEFOLD_ZIG=/path/to/zig, or zig on PATH).
set -eu
cd "$(dirname "$0")/.."
cargo build --release --target aarch64-unknown-linux-gnu -p gatefold "$@"
echo "target/aarch64-unknown-linux-gnu/release/gatefold"
