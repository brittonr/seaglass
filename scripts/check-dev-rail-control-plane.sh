#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"

cargo test --manifest-path "$REPO_ROOT/Cargo.toml" -p seaglass-nickel --test fixture_contracts dev_rail_control_plane_contract_validates_selected_catalog_and_negatives
"$REPO_ROOT/scripts/check-full-test-harness-matrix.sh"
