#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
cd "$REPO_ROOT"

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}"
export RUSTC_WRAPPER="${RUSTC_WRAPPER:-}"

cargo nextest run -p seaglass-cli --test proof_carrying_examples \
  proof_manifest_mutations_fail_with_stable_classes

set +e
output="$({
  SEAGLASS_PROOF_INJECT_MISMATCH=1 cargo nextest run \
    -p seaglass-cli --test proof_carrying_examples \
    every_executable_manifest_entry_produces_accepted_evidence
} 2>&1)"
status=$?
set -e

if [[ "$status" -eq 0 ]]; then
  echo "proof fixture execution self-test failed: injected mismatch unexpectedly passed" >&2
  exit 1
fi

if ! grep -q "injected-proof-mismatch" <<<"$output"; then
  echo "proof fixture execution self-test failed: expected mismatch class was not observed" >&2
  printf '%s\n' "$output" >&2
  exit 1
fi

if grep -Eq "failed to (compile|build|load)|No such file or directory" <<<"$output"; then
  echo "proof fixture execution self-test failed: setup/tool failure masked the mismatch" >&2
  printf '%s\n' "$output" >&2
  exit 1
fi

echo "proof fixture execution self-test passed: controlled runtime mismatch observed"
