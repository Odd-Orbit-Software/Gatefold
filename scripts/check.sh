#!/bin/sh
# Desktop checks. Pi, panel and real-account checks are separate.
set -eu
cd "$(dirname "$0")/.."
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# The web UI: type check, build, and check that web/dist is committed in its
# built form (the Rust binary embeds web/dist).
if command -v pnpm >/dev/null 2>&1 && [ -d web/node_modules ]; then
    (cd web && pnpm -s build >/dev/null)
    if ! git diff --quiet -- web/dist; then
        echo "web/dist is not up to date. Commit the built files." >&2
        git --no-pager diff --stat -- web/dist >&2
    fi
fi
