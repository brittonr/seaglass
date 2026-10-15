# Polars engine policy

Seaglass uses Rust Polars `0.55.2`. All first-party production `LazyFrame` collections use the in-memory engine.

## Collection boundary

`seaglass-dataframe-model::polars_engine::InMemoryCollect` owns the Polars collection call. It performs these steps:

1. Read only the enabled state of the two Polars streaming overrides.
2. Reject an active override.
3. Call `collect_with_engine(Engine::InMemory)`.
4. Accept one `DataFrame` result.
5. Reject a multiple-result response instead of returning an empty table.

First-party production code must call `.collect_in_memory()`. Do not call `LazyFrame::collect()` from a production path.

The adapter is an imperative boundary because it reads process environment and executes a Polars plan. Its override decision is a pure function over boolean facts.

## Unsupported environment inputs

These settings are not supported Seaglass inputs:

- `POLARS_FORCE_STREAMING=1`
- `POLARS_AUTO_STREAMING=1`

The adapter rejects either setting before collection. It does not store or report other environment values.

Process environment is global. A supported host must not change either setting while a query runs.

## Receipt context

Success and failure audit receipts include this redaction-safe diagnostic:

```text
polars_engine_policy=in_memory;polars_streaming_overrides=reject_enabled
```

An override rejection also names the active variable in the stable error. Receipts do not include its raw value.

## Two different streaming paths

Seaglass does not enable Polars `streaming` or `new_streaming` features.

The Seaglass pipeline has a separate source-bounded and chunked-output path. That path slices in-memory lazy plans into ordered chunks.

`ExecutionOptions.enable_streaming` selects the Seaglass path. It does not select the Polars streaming engine.

## Feature and wasm boundary

Every workspace Polars dependency keeps `default-features = false`. The wasm patch layer does not add the Polars streaming engine.

Run these checks after an engine-policy change:

```bash
cargo tree -e features
cargo test -p seaglass-dataframe-model --lib
cargo nextest run --workspace -E 'package(seaglass-pipeline) | package(seaglass-sql)'
scripts/check-polars-feature-donor-rails.sh
scripts/check-polars-feature-donor-rails.sh --self-test
nix build .#checks.x86_64-linux.supported-wasm --no-link -L
```

Use the flake development shell when host Cargo is unavailable.

## Claim boundary

Explicit in-memory selection prevents an upstream default change from selecting another engine on checked paths. It does not prove every Polars operation preserves row order.

Determinism claims remain bounded to the tested plans, fixtures, inputs, versions, and receipts. Future production collection sites need the same adapter and tests.
