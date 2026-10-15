#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
exec env ROOT="$REPO_ROOT" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}" RUSTC_WRAPPER="${RUSTC_WRAPPER:-}" \
  cargo run --quiet --manifest-path "$REPO_ROOT/Cargo.toml" -p seaglass-script-tools --bin check-polars-feature-donor-rails -- "$@"
