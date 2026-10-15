#!/usr/bin/env bash
set -euo pipefail
unset CDPATH

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PIPELINE_REPORT="$REPO_ROOT/seaglass-pipeline/src/validation/report.rs"
CLI_RESULTS="$REPO_ROOT/seaglass-cli/src/cli/results/mod.rs"

if rg --line-number 'std::fs|File::create|CsvWriter|tracing::' "$PIPELINE_REPORT"; then
    echo "validation report effect boundary failed: pipeline report adapter owns publication or logging" >&2
    exit 1
fi

if ! rg --quiet 'seaglass_validation_io::report_owner' "$CLI_RESULTS"; then
    echo "validation report effect boundary failed: CLI shell does not use the validation I/O owner" >&2
    exit 1
fi

echo "validation report effect boundary passed"
