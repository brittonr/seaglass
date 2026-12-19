#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
cd "$REPO_ROOT"

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}"
export RUSTC_WRAPPER="${RUSTC_WRAPPER:-}"

"$REPO_ROOT/scripts/check-example-fixture-coverage.sh"

cargo run -q -p seaglass-script-tools \
  --bin generate-proof-fixture-manifest -- --check

cargo nextest run -p seaglass-runtime-fixtures

cargo nextest run -p seaglass-cli \
  --test proof_carrying_examples \
  --test cli_example_pipelines \
  --test cli_root_examples \
  --test audit_receipt_examples \
  --no-fail-fast

"$REPO_ROOT/scripts/check-example-fixture-execution-self-test.sh"
