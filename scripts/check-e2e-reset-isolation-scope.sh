#!/usr/bin/env bash
set -euo pipefail

script_dir=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" >/dev/null && pwd)
readonly script_dir
repo_root=$(cd -P "$script_dir/.." >/dev/null && pwd)
readonly repo_root

readonly reset_mode='TestIsolationMode::ResetAppState'
readonly storage_tests='seaglass-test-harness/tests/testpipelinepersistence.rs'
readonly file_picker_tests='seaglass-test-harness/tests/interactionfile.rs'
readonly visual_tests='seaglass-test-harness/tests/visualregression.rs'

protected_tests=(
  "$storage_tests"
  "$file_picker_tests"
  "$visual_tests"
)

failed=0
for relative_path in "${protected_tests[@]}"; do
  path="$repo_root/$relative_path"
  if [[ ! -f "$path" ]]; then
    printf 'ERROR: protected E2E test file missing: %s\n' "$relative_path" >&2
    failed=1
    continue
  fi
  if grep -nF "$reset_mode" "$path"; then
    printf 'ERROR: %s must keep fresh/storage isolation, not %s\n' "$relative_path" "$reset_mode" >&2
    failed=1
  fi
done

if [[ "$failed" -ne 0 ]]; then
  exit "$failed"
fi

printf 'E2E reset isolation scope OK: storage, file-picker, and visual tests avoid %s\n' "$reset_mode"
