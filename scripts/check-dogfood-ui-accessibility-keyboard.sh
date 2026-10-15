#!/usr/bin/env bash
set -euo pipefail

unset CDPATH

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
exec env ROOT="$REPO_ROOT" cargo run --quiet --manifest-path "$REPO_ROOT/Cargo.toml" -p seaglass-script-tools --bin check-dogfood-ui-accessibility-keyboard -- "$@"
