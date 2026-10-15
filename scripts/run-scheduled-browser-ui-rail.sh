#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
cd "$REPO_ROOT"

exec env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo run --quiet --manifest-path "$REPO_ROOT/Cargo.toml" -p seaglass-script-tools --bin run-scheduled-browser-ui-rail -- "$@"
