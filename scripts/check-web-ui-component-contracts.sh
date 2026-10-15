#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
cd "$REPO_ROOT"

./scripts/check-web-shared-ui-boundary.rs --self-test
./scripts/check-web-shared-ui-boundary.rs
cargo test -p seaglass-display-model transformation_ui_model::tests
cargo test -p seaglass-viewmodel display::node_ui_logic::tests
cargo test -p seaglass-web transformation_controls::tests
./scripts/check_component_purity.sh
