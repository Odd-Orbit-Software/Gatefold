#!/bin/sh
# Desktop checks. Pi, panel and real-account checks are separate.
set -eu
cd "$(dirname "$0")/.."
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
