# Per-node test fixtures

Per-node fixtures live in `test-support/seaglass-runtime-fixtures` and validate one node with explicit inputs, expected outputs or expected failures, and deterministic execution options.

## Rail

Run the focused rail with:

```bash
env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo test --manifest-path test-support/seaglass-runtime-fixtures/Cargo.toml
```

The rail includes positive fixtures for transform, validation, join, and export-preview node shapes, plus negative fixtures for malformed contracts, missing columns/IDs, invalid params, unsupported versions, forbidden shell effects, and runtime failures.

Checked-in JSON examples:

- `test-support/seaglass-runtime-fixtures/fixtures/node/positive-uppercase.json`
- `test-support/seaglass-runtime-fixtures/fixtures/node/negative-required-value.json`

## Determinism contract

- Fixture options carry a caller-owned timestamp.
- The runner is pure: no browser state, file dialogs, ambient clocks, or global app state.
- Negative fixtures pass only when the expected stable failure label or diagnostic occurs.
