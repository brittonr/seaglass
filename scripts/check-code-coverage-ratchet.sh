#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
SUMMARY_PATH="${SEAGLASS_COVERAGE_SUMMARY:-target/coverage/summary.json}"
COVERAGE_TARGET_DIR="${SEAGLASS_COVERAGE_TARGET_DIR:-target/coverage-target}"
IGNORE_FILENAME_REGEX="${SEAGLASS_COVERAGE_IGNORE_FILENAME_REGEX:-(^|/)vendor/}"
CHECKER=(cargo run --quiet --manifest-path "$REPO_ROOT/Cargo.toml" -p seaglass-script-tools --bin check-code-coverage-ratchet --)

usage() {
  echo "usage: check-code-coverage-ratchet.sh [--metadata-only|--run|--check-summary <path>]" >&2
}

run_checker() {
  env ROOT="$REPO_ROOT" "${CHECKER[@]}" "$@"
}

run_coverage() {
  cd "$REPO_ROOT"
  mkdir -p "$(dirname "$SUMMARY_PATH")"
  if cargo llvm-cov --version >/dev/null 2>&1; then
    env CARGO_TARGET_DIR="$COVERAGE_TARGET_DIR" RUSTC_WRAPPER= CARGO_INCREMENTAL=0 \
      cargo llvm-cov nextest --workspace -P ci --summary-only --json --output-path "$SUMMARY_PATH" --ignore-filename-regex "$IGNORE_FILENAME_REGEX" --no-cfg-coverage
  else
    env CARGO_TARGET_DIR="$COVERAGE_TARGET_DIR" RUSTC_WRAPPER= CARGO_INCREMENTAL=0 \
      nix shell nixpkgs#llvmPackages.llvm nixpkgs#cargo-llvm-cov -c sh -c \
      'LLVM_COV=$(command -v llvm-cov) LLVM_PROFDATA=$(command -v llvm-profdata) cargo llvm-cov nextest --workspace -P ci --summary-only --json --output-path "$0" --ignore-filename-regex "$1" --no-cfg-coverage' "$SUMMARY_PATH" "$IGNORE_FILENAME_REGEX"
  fi
  run_checker --check-summary "$SUMMARY_PATH"
}

case "${1:---metadata-only}" in
  --metadata-only)
    shift || true
    if [ "$#" -ne 0 ]; then usage; exit 1; fi
    run_checker --metadata-only
    ;;
  --run)
    shift || true
    if [ "$#" -ne 0 ]; then usage; exit 1; fi
    run_coverage
    ;;
  --check-summary)
    shift || true
    if [ "$#" -ne 1 ]; then usage; exit 1; fi
    run_checker --check-summary "$1"
    ;;
  *)
    usage
    exit 1
    ;;
esac
