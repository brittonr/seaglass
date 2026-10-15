#!/usr/bin/env bash
set -euo pipefail
unset CDPATH
REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT"
exec cargo run --quiet -p seaglass-script-tools --bin check-http-webhook-production-promotion-evidence -- "$@"
