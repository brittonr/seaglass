#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
ARTIFACT_DIR="${SEAGLASS_BROWSER_E2E_DEFAULT_ARTIFACT_DIR:-$REPO_ROOT/target/browser-e2e-default-rail}"
READY_LOG="$ARTIFACT_DIR/app-serve.log"
PRECLEAN_LOG="$ARTIFACT_DIR/preclean.log"
NEXTEST_LOG="$ARTIFACT_DIR/nextest.log"
TEARDOWN_LOG="$ARTIFACT_DIR/teardown.log"
TEARDOWN_STATUS="$ARTIFACT_DIR/teardown-status.txt"
RETRY_JSONL="$ARTIFACT_DIR/retries.jsonl"
RETRY_REPORT="$ARTIFACT_DIR/retry-flake-report.txt"
TIMING_JSONL="$ARTIFACT_DIR/timings.jsonl"
TIMING_REPORT="$ARTIFACT_DIR/timing-hotspots.md"

cd "$REPO_ROOT"
BRIDGE_URL="http://127.0.0.1:${SEAGLASS_OMP_BROWSER_PORT:-8234}/v1/tabs"
if ! curl --fail --silent --show-error --max-time 5 "$BRIDGE_URL" | python3 -c 'import json,sys; tabs=json.load(sys.stdin)["tabs"]; assert isinstance(tabs,list)' >/dev/null; then
  printf 'OMP browser bridge unavailable at %s. In OMP JavaScript Eval, load %%load ./scripts/omp-browser-bridge.js then run await runOmpBrowserRail({ command: ["./scripts/run-browser-e2e-default-rail.sh"] }).\n' "$BRIDGE_URL" >&2
  exit 1
fi
mkdir -p "$ARTIFACT_DIR"
rm -f "$RETRY_JSONL" "$RETRY_REPORT" "$TIMING_JSONL" "$TIMING_REPORT"

cleanup() {
  local status="$?"
  if ./scripts/serve-app.sh --stop >"$TEARDOWN_LOG" 2>&1; then
    printf 'teardown=pass\n' >"$TEARDOWN_STATUS"
  else
    printf 'teardown=fail\n' >"$TEARDOWN_STATUS"
    status=1
  fi
  return "$status"
}
trap cleanup EXIT

./scripts/serve-app.sh --stop >"$PRECLEAN_LOG" 2>&1 || true
./scripts/serve-app.sh --daemon >"$READY_LOG" 2>&1

set +e
env CARGO_TARGET_DIR=target RUSTC_WRAPPER= SEAGLASS_RETRY_JSONL="$RETRY_JSONL" SEAGLASS_TIMING_JSONL="$TIMING_JSONL" cargo nextest run -p seaglass-test-harness -P browser-e2e-default --run-ignored only --build-jobs 1 2>&1 | tee "$NEXTEST_LOG"
NEXTEST_STATUS=${PIPESTATUS[0]}
set -e

set +e
env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo run --quiet -p seaglass-script-tools --bin check-retry-flake-budget -- \
  --input "$RETRY_JSONL" \
  --out "$RETRY_REPORT" \
  --mode enforcing \
  --retry-pass-budget 0 \
  --retry-failure-budget 0 \
  --timeout-budget 0 \
  --panic-budget 0
BUDGET_STATUS=$?
set -e

if [ -s "$TIMING_JSONL" ]; then
  env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo run --quiet -p seaglass-script-tools --bin profile-harness-timing -- "$TIMING_JSONL" >"$TIMING_REPORT"
else
  printf '## timing hotspots\n\nNo timing records captured for this rail run.\n' >"$TIMING_REPORT"
fi

if [ "$NEXTEST_STATUS" -ne 0 ]; then
  exit "$NEXTEST_STATUS"
fi
exit "$BUDGET_STATUS"
