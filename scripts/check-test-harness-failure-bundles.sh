#!/usr/bin/env bash
# Validate that the browser test harness emits useful, redacted failure bundles.
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
exec env ROOT="$REPO_ROOT" cargo run --quiet --manifest-path "$REPO_ROOT/Cargo.toml" -p seaglass-script-tools --bin check-test-harness-failure-bundles -- "$@"
