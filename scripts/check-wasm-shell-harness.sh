#!/usr/bin/env bash
# Run the nested WASM shell harness so browser-only helpers do not bypass root validation.
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
exec env ROOT="$REPO_ROOT" cargo run --quiet --manifest-path "$REPO_ROOT/Cargo.toml" -p seaglass-script-tools --bin check-wasm-shell-harness -- "$@"
