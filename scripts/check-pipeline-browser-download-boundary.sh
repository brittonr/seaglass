#!/usr/bin/env bash
set -euo pipefail
unset CDPATH

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PIPELINE_SOURCE="$REPO_ROOT/seaglass-pipeline/src"
PIPELINE_MANIFEST="$REPO_ROOT/seaglass-pipeline/Cargo.toml"

if rg --line-number 'use (wasm_bindgen|web_sys|js_sys)|BlobPropertyBag|HtmlAnchorElement|trigger_text_download' "$PIPELINE_SOURCE"; then
    echo "pipeline browser download boundary failed: pipeline source contains browser adapter imports" >&2
    exit 1
fi

if rg --line-number '^(wasm-bindgen|web-sys|js-sys)[[:space:]]*=' "$PIPELINE_MANIFEST"; then
    echo "pipeline browser download boundary failed: pipeline manifest owns browser download dependencies" >&2
    exit 1
fi

if ! rg --quiet '^seaglass-platform[[:space:]]*=' "$PIPELINE_MANIFEST"; then
    echo "pipeline browser download boundary failed: platform adapter dependency is absent" >&2
    exit 1
fi

echo "pipeline browser download boundary passed"
