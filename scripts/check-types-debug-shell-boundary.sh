#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
types_debug="$repo_root/seaglass-types/src/debug.rs"
platform_debug="$repo_root/seaglass-platform/src/diagnostics.rs"

if rg -n 'tracing::|AtomicU64|static[[:space:]]+DEBUG|OnceLock|lazy_static!' "$types_debug"; then
  echo "shared debug compatibility path owns shell state or effects" >&2
  exit 1
fi

if rg -n 'debug_command_execution|debug_component_render|debug_transformation_action|set_debug_enabled|init_debug_system' "$types_debug"; then
  echo "shared debug compatibility path exposes shell operations" >&2
  exit 1
fi

rg -q 'pub struct TracingDiagnosticSink' "$platform_debug"
rg -q 'impl DiagnosticSink for TracingDiagnosticSink' "$platform_debug"
rg -q 'sequence: u64' "$repo_root/seaglass-platform-core/src/diagnostics.rs"

echo "types debug shell boundary: PASS"
