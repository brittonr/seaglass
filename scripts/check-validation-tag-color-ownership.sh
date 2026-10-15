#!/usr/bin/env bash
set -euo pipefail
unset CDPATH

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TAG_POLICY_PATH="$REPO_ROOT/seaglass-types/src/pipeline/validation/tags.rs"
VALIDATION_PATH="$REPO_ROOT/seaglass-types/src/pipeline/validation"

if rg --line-number 'OnceLock|TAG_COLORS|#[0-9A-Fa-f]{6}|with_defaults|get_tag_color' "$TAG_POLICY_PATH"; then
    echo "validation tag color ownership guard failed: shared types contain UI color policy" >&2
    exit 1
fi

if rg --line-number 'crate::pipeline::validation_tags|validation_tags::tags' "$VALIDATION_PATH"; then
    echo "validation tag color ownership guard failed: validation domain queries UI color policy" >&2
    exit 1
fi

echo "validation tag color ownership guard passed"
