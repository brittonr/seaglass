# Deterministic execution boundary

Seaglass separates replay-sensitive execution facts from operator convenience wrappers. Any path that claims byte-identical replay, audit receipt evidence, cache evidence, or deterministic test evidence must pass semantic facts explicitly into the core. Shells may still capture wall-clock time, generated IDs, filesystem metadata, or elapsed-time diagnostics when those values are labeled as compatibility/operator behavior and are not used as replay proof.

## Boundary taxonomy

| Class | Meaning | Allowed examples | Replay/audit rule |
| --- | --- | --- | --- |
| Core-owned explicit input | A semantic fact that can change outputs, receipts, hashes, cache decisions, or replay behavior. | `ExecutionOptions::execution_timestamp`, `ExecutionFacts`, fixed SQL `now_utc`, caller-supplied IDs. | Must be supplied by the caller or shell boundary before core execution. Missing required replay facts fail closed. |
| Shell-owned compatibility | An imperative entrypoint that captures ambient values for ad hoc UI/CLI/runtime convenience. | `ExecutionOptions::default()`, `WasmEngine::new()`, deprecated runtime replay wrappers, web command timestamp helpers. | Must not be documented as byte-identical replay or audit evidence; docs point to explicit alternatives. |
| Observational-only instrumentation | Timing/logging/diagnostic facts that do not influence outputs, receipts, hashes, cache keys, or replay decisions. | `Instant::now()` elapsed-time logging, benchmark timers, user-visible local filenames. | May remain ambient if audits record why it is non-semantic. |

## Current surface map

| Surface | Shell boundary | Deterministic core alternative | Classification / notes |
| --- | --- | --- | --- |
| Pipeline executor | `execute_pipeline_with_options(..., ExecutionOptions::default())` fills a compatibility timestamp through `execution_timestamp_boundary()`. | Build `DeterministicExecutionRequest::new(fixed_utc, facts, options)` and call `execute_pipeline_with_deterministic_request(...)`; audit receipt builders reject missing timestamps. | Core-owned explicit for replay/audit/cache evidence. Compatibility default is not replay proof. |
| Embedded runtime | `execute_in_memory(...)` and `execute_file(...)` accept default options for ad hoc host apps; deprecated `reapply_node_transformations(...)` captures time before delegating. | Build a runtime proof request with explicit timestamp/facts or use `ExecutionOptions { execution_timestamp: Some(fixed_utc), execution_facts: Some(facts), require_explicit_execution_timestamp: true, ..Default::default() }`; use `reapply_node_transformations_at(...)` for transform replay. | Runtime shell convenience remains labeled; replay callers choose the explicit options. |
| CLI/headless | Argument parsing converts `--execution-timestamp` into `ExecutionOptions`; `--audit-receipt` requires it. | `seaglass-cli ... --audit-receipt <path> --execution-timestamp <RFC3339>` / `seaglass-run ... --report-json ... --execution-timestamp <RFC3339>`. | Shell-owned parsing, core-owned timestamp after options construction. |
| SQL engine | `create_engine()` / `WasmEngine::new()` capture one wall-clock value for shell convenience. | `create_engine_at(...)`, `WasmEngine::new_at(...)`, `translate_at(...)`, and `execute_at(...)`. | Time-dependent SQL such as `NOW`, `CURRENT_DATE`, and `CURRENT_TIMESTAMP` needs explicit context for replay. |
| Web UI | `seaglass-web/src/time.rs` and `seaglass-web/src/ids.rs` centralize ambient timestamps, merge instants, local filenames, and UUID minting. | Viewmodel/document/layout APIs receive completed timestamps, instants, and IDs from the shell. | Shell-owned; deterministic tests use fixed caller-supplied facts below the web boundary. |
| Cache | Native cache APIs expose ambient timestamp wrappers only for live storage maintenance and stats. Explicit `*_at(...)` cache APIs already back executor hit/miss, write, and stats paths. Executor replay/cache evidence derives the semantic cache timestamp from `ExecutionOptions::execution_timestamp` before orchestrator result construction. | Use `PipelineCache::{get_with_provenance_at,put_with_provenance_at,stats_at}` / `UnifiedCache::*_at` when a cache timestamp can affect replay, receipts, cache-aware results, or deterministic tests. Keep `get_with_provenance`, `put_with_provenance`, and `stats` as storage-maintenance compatibility wrappers. | Classified: semantic replay timestamp is explicit; live cache maintenance timestamps remain shell/storage-owned and are not typed artifact provenance or audit receipt fields. |
| Observability/performance | Scheduler/orchestrator/benchmarks use `Instant::now()` for elapsed duration and logs. | None required unless a duration enters receipts, hashes, output data, cache keys, or replay decisions. | Observational-only, not a semantic replay input. |

## Implementation slices to drain separately

1. Deterministic proof requests are the replay API: `DeterministicExecutionRequest` validates timestamp and fact completeness, sets proof-mode receipt identity, and avoids treating `ExecutionOptions::default()` as proof evidence.
2. Cache boundary classification is complete: executor replay/cache evidence uses explicit cache timestamp APIs fed from `ExecutionOptions::execution_timestamp`; native ambient cache wrappers remain storage-maintenance compatibility and are covered by focused tests in `seaglass-pipeline/src/cache/native.rs`, `executor/orchestrator.rs`, and `executor/audit_receipt.rs`.
3. Transform SQL replay callers use explicit SQL time context through `execute_transformation_expr_at(...)` and transform `*_at(...)` helpers; default `create_engine()` paths remain compatibility wrappers.
4. Keep web/CLI ID and timestamp enforcement as shell-boundary spotchecks rather than broad refactors; both already have centralized helper seams.
5. Treat third-party `patches/polars-*`, examples, benches, and dogfood script tool timestamps as out of scope unless they start affecting Seaglass receipts, hashes, cache keys, or output data.

## Verification plan

- OpenSpec: `openspec validate roi-05-deterministic-execution-contract --strict` and `openspec validate --all --strict`.
- Docs hygiene: `git diff --check` and a targeted search for replay docs that mention `ExecutionOptions::default()` without the compatibility warning.
- Focused future implementation checks:
  - Pipeline/runtime: replay/audit timestamp tests in `seaglass-pipeline` and `seaglass-runtime`.
  - CLI: audit receipt acceptance tests around missing and fixed `--execution-timestamp`.
  - SQL: `seaglass-sql` tests covering `translate_at(...)` / `execute_at(...)` for `NOW` and `CURRENT_TIMESTAMP`.
  - Web: shell helper inventory for `Uuid::new_v4()` and ambient clock reads under `seaglass-web/src/{ids,time}.rs`.
  - Cache: focused cache timestamp tests in `seaglass-pipeline/src/cache/native.rs`, `seaglass-pipeline/src/executor/orchestrator.rs`, and `seaglass-pipeline/src/executor/audit_receipt.rs` prove explicit replay timestamps, storage-only ambient wrappers, pre-epoch fail-closed behavior, and receipt omission of storage timestamps.
