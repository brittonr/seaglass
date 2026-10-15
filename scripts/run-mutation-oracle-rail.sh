#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
cd "$REPO_ROOT"

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}"
export RUSTC_WRAPPER=""

"$REPO_ROOT/scripts/check-mutation-oracle-policy.sh"

if command -v cargo-mutants >/dev/null 2>&1 || cargo mutants --version >/dev/null 2>&1; then
  exec cargo run -q -p seaglass-script-tools --bin run-mutation-oracle-rail -- \
    --run --receipt target/mutation-oracle/receipt.json
fi

exec nix develop "$REPO_ROOT" -c env \
  CARGO_TARGET_DIR="$CARGO_TARGET_DIR" \
  RUSTC_WRAPPER= \
  cargo run -q -p seaglass-script-tools --bin run-mutation-oracle-rail -- \
    --run --receipt target/mutation-oracle/receipt.json
