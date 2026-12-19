#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
cd "$REPO_ROOT"

OUTPUT_ROOT="${OUTPUT_ROOT:-.seaglass-test-tmp/true-e2e-demo}"
mkdir -p "$OUTPUT_ROOT"
rm -f "$OUTPUT_ROOT/output.csv" "$OUTPUT_ROOT/report.json" "$OUTPUT_ROOT/receipt.json"

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}"
export RUSTC_WRAPPER="${RUSTC_WRAPPER:-}"

cargo run -p seaglass-cli --bin seaglass-run -- \
  -p examples/true-e2e-demo/pipeline.ncl \
  -o "$OUTPUT_ROOT/output.csv" \
  --audit-receipt "$OUTPUT_ROOT/receipt.json" \
  --execution-timestamp 2026-07-01T00:00:00Z \
  --report-json "$OUTPUT_ROOT/report.json"

cmp "$OUTPUT_ROOT/output.csv" examples/true-e2e-demo/expected-output.csv

cargo run -p seaglass-script-tools --bin build-true-e2e-demo-packet -- \
  --output-root "$OUTPUT_ROOT" \
  --output-csv "$OUTPUT_ROOT/output.csv" \
  --report-json "$OUTPUT_ROOT/report.json" \
  --receipt-json "$OUTPUT_ROOT/receipt.json" \
  --packet-json "$OUTPUT_ROOT/packet.json" \
  --packet-md "$OUTPUT_ROOT/packet.md"

printf 'true E2E demo headless replay and packet passed: %s\n' "$OUTPUT_ROOT"
