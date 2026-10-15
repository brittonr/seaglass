#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
TARGET_BACKUP=""

restore_target() {
  local status=$?
  if [[ -n "$TARGET_BACKUP" ]]; then
    rm -rf "$REPO_ROOT/target"
    if [[ -L "$TARGET_BACKUP" || -e "$TARGET_BACKUP" ]]; then
      mv "$TARGET_BACKUP" "$REPO_ROOT/target"
    fi
  fi
  exit "$status"
}

prepare_target_dir() {
  if [[ -L "$REPO_ROOT/target" ]]; then
    TARGET_BACKUP="$REPO_ROOT/.target-symlink-backup-postgres-live-$$"
    mv "$REPO_ROOT/target" "$TARGET_BACKUP"
    mkdir -p "$REPO_ROOT/target"
    trap restore_target EXIT
  fi
}

run_harness_tests() {
  env \
    RUSTC_WRAPPER= \
    CARGO_BUILD_RUSTC_WRAPPER= \
    cargo nextest run \
      -p seaglass-test-harness \
      --test postgres_live \
      "$@"
}

cd "$REPO_ROOT"
prepare_target_dir
run_harness_tests

ran_live=false

if [[ "${SEAGLASS_POSTGRES_LIVE_SMOKE:-}" == "1" ]]; then
  run_harness_tests -E 'test(live_postgres_smoke_emits_redacted_receipt)' --run-ignored only --build-jobs 1
  ran_live=true
fi

if [[ "${SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE:-}" == "1" ]]; then
  run_harness_tests -E 'test(live_postgres_rust_adapter_smoke_emits_redacted_receipt)' --run-ignored only --build-jobs 1
  ran_live=true
fi

if [[ "$ran_live" == false ]]; then
  echo "postgres live integration skipped: set SEAGLASS_POSTGRES_LIVE_SMOKE=1 or SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1 with host-owned Postgres policy to run ignored live tests"
fi
