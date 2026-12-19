#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
cd "$REPO_ROOT"

./scripts/check-web-shared-ui-boundary.rs --self-test
./scripts/check-web-shared-ui-boundary.rs
cargo test -p seaglass-display-model --lib transformation_ui_model::tests
cargo test -p seaglass-viewmodel --lib display::node_ui_logic::tests
# The transformation control surface now lives in `dynamic_transformation_form`;
# cargo exits 0 when a filter matches nothing, so keep this pointing at a live module.
cargo test -p seaglass-web --lib components::dynamic_transformation_form::
./scripts/check_component_purity.sh
