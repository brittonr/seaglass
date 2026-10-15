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
    TARGET_BACKUP="$REPO_ROOT/.target-symlink-backup-s3-live-$$"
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
      --test s3_live \
      "$@"
}

cd "$REPO_ROOT"
prepare_target_dir
run_harness_tests

if [[ "${SEAGLASS_S3_LIVE_SMOKE:-}" != "1" ]]; then
  echo "s3 live integration skipped: set SEAGLASS_S3_LIVE_SMOKE=1 with host-owned S3 policy to run ignored live test"
  exit 0
fi

run_harness_tests --run-ignored only --build-jobs 1
