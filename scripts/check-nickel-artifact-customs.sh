#!/usr/bin/env bash
set -euo pipefail

cargo test -p seaglass-nickel --test fixture_contracts nickel_artifact_customs_policy_validates_candidates_and_negatives
cargo test -p seaglass-config-nickel --lib nickel_artifact_customs
