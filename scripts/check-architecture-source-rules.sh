#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
cd "$REPO_ROOT"
exec env RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= cargo run --quiet --manifest-path "$REPO_ROOT/Cargo.toml" -p seaglass-script-tools --bin check-architecture-source-rules -- "$@"
