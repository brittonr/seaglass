#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
run_command="$repo_root/seaglass-viewmodel/src/commands/run_pipeline_command.rs"
apply_command="$repo_root/seaglass-viewmodel/src/commands/transformation_application_command.rs"
adapter="$repo_root/seaglass-viewmodel/src/adapters/execution.rs"
contract="$repo_root/seaglass-command-model/src/execution/mod.rs"

if rg -n 'seaglass_runtime|tracing::' "$run_command" "$apply_command"; then
  echo "selected execution command owns runtime or tracing effects" >&2
  exit 1
fi

rg -q 'pub trait Port' "$contract"
rg -q 'pub fn prepare_run' "$contract"
rg -q 'pub fn prepare_node' "$contract"
rg -q 'impl seaglass_command_model::execution::Port for RuntimeAdapter' "$adapter"
rg -q 'adapters::execution::RuntimeAdapter' "$repo_root/seaglass-web/src"

echo "viewmodel execution port boundary: PASS"
