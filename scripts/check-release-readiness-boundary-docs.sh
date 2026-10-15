#!/usr/bin/env bash
set -euo pipefail
unset CDPATH
REPO_ROOT="${ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$REPO_ROOT"
exec env ROOT="$REPO_ROOT" cargo run --quiet -p seaglass-script-tools --bin check-release-readiness-boundary-docs -- "$@"
