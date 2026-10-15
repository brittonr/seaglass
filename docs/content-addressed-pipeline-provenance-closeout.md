# Content-addressed pipeline provenance closeout

This closeout records the runtime-matrix and focused verification rails for `add-content-addressed-pipeline-provenance`.

The executable matrix row lives in `seaglass-pipeline/tests/fixtures/runtime_matrix.ncl` as `content-addressed-provenance-closeout`. It classifies the content-addressed feature family without claiming a distributed runtime or broad product promotion.

## Matrix axes

The runtime matrix now explicitly classifies these state/failure axes:

- `content-addressed identity`
- `typed artifact provenance`
- `executable transcript replay`
- `refactor unresolved-reference diagnostics`
- `shell-owned capability audit`
- `remote dependency sync preconditions`
- `schema/type discovery catalog`
- `provenance mismatch`
- `transcript expected failure`
- `unresolved refactor reference`
- `remote dependency mismatch`
- `invalid schema/type discovery metadata`

`seaglass-pipeline/tests/fixtures/runtime_feature_inventory.ncl` names the source files for those axes so future checker updates can audit drift.

## Focused closeout rails

Run these from a clean checkout when closing or revalidating the change:

```bash
set -euo pipefail
RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$PWD/target cargo test -p seaglass-types pipeline::fingerprint -- --nocapture
RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$PWD/target cargo test -p seaglass-pipeline artifact_provenance -- --nocapture
RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$PWD/target cargo test -p seaglass-script-tools transcript_runner::tests -- --nocapture
RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$PWD/target cargo test -p seaglass-types refactor_session -- --nocapture
RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$PWD/target cargo test -p seaglass-types execution_capabilities -- --nocapture
RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$PWD/target cargo test -p seaglass-types remote_dependency_sync -- --nocapture
RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$PWD/target cargo test -p seaglass-types schema_type_discovery -- --nocapture
RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$PWD/target cargo check -p seaglass-types --lib
RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$PWD/target cargo check -p seaglass-pipeline --lib
RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$PWD/target cargo check -p seaglass-script-tools --lib
scripts/check-pipeline-runtime-test-matrix.rs \
  --manifest seaglass-pipeline/tests/fixtures/runtime_matrix.ncl \
  --feature-inventory seaglass-pipeline/tests/fixtures/runtime_feature_inventory.ncl \
  --skip-target-discovery
openspec validate --all --strict
git diff --check
```

## Scope boundaries

- Remote execution remains future-only. The landed code validates hash-addressed preconditions; it does not choose peers, open network connections, copy blobs, inspect credentials, or schedule remote work.
- Schema/type discovery remains pure metadata. It does not execute transformations, load artifacts, query connector catalogs, inspect credentials, or decide freshness by itself.
- Transcript execution is a deterministic fixture runner, not a process shell or full user workflow engine.
- Refactor diagnostics classify unresolved references and runnable unaffected candidates; they do not mutate runtime graph state by themselves.
