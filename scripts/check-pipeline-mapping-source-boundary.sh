#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bridge="$repo_root/seaglass-pipeline/src/transformation_bridge.rs"
contract="$repo_root/seaglass-pipeline/src/mapping/source/mod.rs"
native_adapter="$repo_root/seaglass-pipeline/src/mapping/source/native.rs"

if rg -n 'std::fs|File::open|read_to_string|read_to_end' "$bridge" "$contract"; then
  echo "reusable mapping preparation performs filesystem I/O" >&2
  exit 1
fi

rg -q 'pub trait Port' "$contract"
rg -q 'pub fn prepare_params' "$contract"
rg -q 'impl super::Port for Adapter' "$native_adapter"

echo "pipeline mapping source boundary: PASS"
