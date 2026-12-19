#!/usr/bin/env bash
set -euo pipefail

# `cargo test` exits 0 when a filter matches no test, so require a pass count as well.
run_guarded() {
  local out
  out=$(cargo test "$@" 2>&1)
  printf '%s\n' "$out"
  grep -qE '[1-9][0-9]* passed' <<<"$out"
}

run_guarded -p seaglass-nickel --test fixture_contracts nickel_artifact_customs_policy_validates_candidates_and_negatives
run_guarded -p seaglass-config-nickel --lib intake::tests
