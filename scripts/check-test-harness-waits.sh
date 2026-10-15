#!/usr/bin/env bash
# Reject unreviewed raw sleeps, settle calls, and unnamed timeout literals in selected browser harness paths.
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
exec env ROOT="$REPO_ROOT" cargo run --quiet --manifest-path "$REPO_ROOT/Cargo.toml" -p seaglass-script-tools --bin check-test-harness-waits -- "$@"
