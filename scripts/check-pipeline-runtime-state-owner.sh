#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
owner="$repo_root/seaglass-pipeline-runtime-state/src/lib.rs"
compatibility="$repo_root/seaglass-types/src/pipeline/mod.rs"
pipeline_schema="$repo_root/seaglass-pipeline/src/schema.rs"

if rg -n 'polars|seaglass_ui|seaglass_document|tracing::|std::fs|web_sys' "$owner"; then
  echo "pipeline runtime state owner contains backend, UI, document, or shell effects" >&2
  exit 1
fi

rg -q 'pub use seaglass_pipeline_runtime_state' "$compatibility"
rg -q 'pub use seaglass_pipeline_runtime_state' "$pipeline_schema"
rg -q 'pub struct NodeRuntimeCacheState' "$owner"
rg -q 'pub enum NodeRuntimeStateError' "$owner"

echo "pipeline runtime state owner: PASS"
