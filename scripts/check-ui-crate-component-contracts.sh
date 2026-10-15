#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
cd "$REPO_ROOT"

./scripts/check-ui-rats-backing.rs --self-test
./scripts/check-ui-rats-backing.rs
exec cargo test -p seaglass-ui panel_header::tests
