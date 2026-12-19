#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
env ROOT="$REPO_ROOT" cargo run --quiet --manifest-path "$REPO_ROOT/Cargo.toml" \
  -p seaglass-script-tools --bin check-generated-artifacts -- "$@"

env ROOT="$REPO_ROOT" cargo run --quiet --manifest-path "$REPO_ROOT/Cargo.toml" \
  -p seaglass-script-tools --bin generate-proof-fixture-manifest -- --check

"$REPO_ROOT/scripts/check-mutation-oracle-policy.sh"
