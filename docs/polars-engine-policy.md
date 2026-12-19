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

Seaglass source-bounded execution supports eligible single-file CSV-to-CSV,
Parquet-to-Parquet, and explicit `.jsonl`/`.ndjson` source-to-sink pairs. It
reads bounded chunks (Parquet: one admitted row group at a time), runs them
without enabling Polars streaming, and publishes staged output after validation
and receipt construction. Source-bounded Parquet rejects a row group above the
configured chunk-row or byte budget; the default chunk-row limit is 10,000.
Other requested streaming modes use chunked-output compatibility, which
materializes the entire input and result before slicing output into chunks.
When a caller supplies a DataFrame, it takes precedence over any configured
file source. Explicit streaming then uses chunked-output compatibility rather
than reading that file through source-bounded streaming. A configured file's
size does not auto-select streaming for an overriding frame. Preflight callers
must specify whether execution will supply a DataFrame so its reported mode
matches the eventual run. The configured Excel source's explicit-streaming
restriction does not apply when a caller explicitly supplies a DataFrame;
with a CSV sink, execution and supplied-input preflight use chunked-output
compatibility. Without an explicitly supplied frame, existing Excel-source
checks remain unchanged.
Provider authority and unsupported-transform restrictions still apply.
Auto-streaming requires a caller-supplied `streaming_config`; the default run
stays in memory even for large files. Explicit `enable_streaming` selects
Seaglass planning with default chunk settings when no config was supplied,
not the Polars streaming engine.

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

## Grouped output order

Output digests and receipts hash rows in order, so every order-sensitive operation on the execution path pins its row order explicitly instead of relying on the in-memory engine's current behavior. The contract:

| Operation | Output order | Pinned by |
| --- | --- | --- |
| `Aggregate`, `GroupBy` (`seaglass-pipeline` `lazy_execution/execution_engine.rs`) | one row per group, in the order each group's first row appears in the input | `group_by_stable` |
| SQL `GROUP BY`, including `ROLLUP`/`CUBE`/`GROUPING SETS` levels (`seaglass-sql` `plan/join.rs`) | first appearance per level; levels concatenated in order | `group_by_stable`, `UnionArgs { maintain_order: true }` |
| GROUP BY validation rules (`executor/aggregate_validation.rs`) | first appearance | `group_by_stable` |
| `Sum`/`Count`/`Average`/`Min`/`Max` with `group_by` | input row order (window broadcast, no reduction) | `over(...)` maps results back to rows |
| `Deduplicate`, SQL `DISTINCT`/`DISTINCT ON`, `UNION`, `INTERSECT`, `EXCEPT` branch distincts | first kept row's position | `unique_stable` |
| `Sort`, SQL `ORDER BY`, ordered windows | sort keys, ties in input order | `with_maintain_order(true)` |
| `Join`, SQL joins, correlated `EXISTS`/`IN`, `INTERSECT`/`EXCEPT` joins, recursive CTE de-duplication | left input order | `MaintainOrderJoin::Left` |
| `UNION ALL`, `VALUES`, grouping-set and outer-join concatenation | branch order | `UnionArgs` (`maintain_order` defaults to `true` in 0.55.2) |

No pipeline transformation pivots; there is no pivot path to pin. A grouped node's output order is therefore specified everywhere, and no node's output is digested order-insensitively.

`seaglass-cli`'s `grouped_output_and_receipts_do_not_depend_on_polars_thread_count` (`seaglass-cli/tests/audit/receipt/acceptance/part5.rs`) runs `Aggregate`, `GroupBy`, and SQL `GROUP BY` over 5,003 generated groups in separate CLI processes with `POLARS_MAX_THREADS` set to 1, 2, 3, and 8, lazy and eager, and requires identical output bytes, first-appearance key order, and byte-identical receipts. Polars reads `POLARS_MAX_THREADS` once, when its global pool is built, so only separate processes vary the thread count.

Polars upgrade checklist:

1. Confirm `LazyFrame::group_by` still means unordered and `group_by_stable` still keeps first-appearance order (`maintain_order: true`), including under any engine Seaglass selects.
2. Confirm `unique_stable`, `SortMultipleOptions::with_maintain_order`, `MaintainOrderJoin::Left`, and the `UnionArgs::default()` value of `maintain_order` keep their meaning; Python Polars 2.0 made the streaming engine the default and stopped guaranteeing row order where an operation does not require it.
3. Search the workspace for new `group_by(`, `unique(`, `JoinArgs::new(`, `concat(`, and pivot call sites and pin each one or record it in the table above.
4. Run the thread-count test above, `cargo nextest run -p seaglass-pipeline -E 'test(grouping_emits_groups_in_first_appearance_order)'`, and the aggregate-validation and SQL GROUP BY suites.

## Claim boundary

Explicit in-memory selection prevents an upstream default change from selecting another engine on checked paths. It does not prove every Polars operation preserves row order.

Determinism claims remain bounded to the tested plans, fixtures, inputs, versions, and receipts. Future production collection sites need the same adapter and tests.
