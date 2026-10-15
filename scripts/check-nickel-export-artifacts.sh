#!/usr/bin/env bash
set -euo pipefail

cargo test -p seaglass-nickel --test fixture_contracts nickel_export_artifact_manifest_validates_selected_jobs_and_negatives
cargo test -p seaglass-config-nickel --lib nickel_export_artifacts
