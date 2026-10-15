#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
main="$repo_root/seaglass-cli/src/main.rs"
results="$repo_root/seaglass-cli/src/cli/results/mod.rs"
runtime_adapter="$repo_root/seaglass-runtime/src/export.rs"
display_adapter="$repo_root/seaglass-dataframe-display-adapter/src/dataframe/profile.rs"

if rg -n 'polars::|seaglass_pipeline::' "$main" "$results"; then
  echo "selected CLI result path exposes Polars or pipeline internals" >&2
  exit 1
fi

rg -q 'seaglass_runtime::RuntimeTable' "$results"
rg -q 'pub fn runtime_table_to_dataframe' "$runtime_adapter"
rg -q 'pub fn column_profiles_from_runtime_table' "$display_adapter"
rg -q 'seaglass_runtime::save_runtime_table_output' "$results"

echo "CLI runtime display boundary: PASS"
