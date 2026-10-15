#!/usr/bin/env bash
set -euo pipefail
unset CDPATH

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FORBIDDEN_PATTERN='GLOBAL_REGEX_CACHE|global_regex_cache|get_cached_regex|OnceLock<RegexCache>'

if rg --line-number "$FORBIDDEN_PATTERN" \
    "$REPO_ROOT/seaglass-types/src" \
    "$REPO_ROOT/seaglass-transform-polars/src"; then
    echo "regex cache ownership guard failed: production source contains hidden global cache access" >&2
    exit 1
fi

echo "regex cache ownership guard passed"
