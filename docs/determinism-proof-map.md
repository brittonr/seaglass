# Determinism proof map

Generated from `docs/determinism-proof-map.ncl`. Do not edit by hand; run `scripts/check-determinism-proof-map.rs` after changing the Nickel source.

| Surface | Owner | Classification | Reason | Verification |
| --- | --- | --- | --- | --- |
| `pipeline.audit-receipt.proof-request` | pipeline-execution | proof-grade | DeterministicExecutionRequest requires explicit timestamp and execution facts before building proof-mode options. | `scripts/check-determinism-proof-map.rs --self-test && scripts/check-determinism-proof-map.rs` |
| `sql.computed-column.compat-wrapper` | expressions | compat-shell | ComputedColumnTransformation::execute keeps the legacy create_engine() convenience path for ad hoc callers. | `scripts/check-ambient-fact-boundary.rs --self-test && scripts/check-ambient-fact-boundary.rs` |
| `sql.computed-column.explicit-time` | expressions | proof-grade | Computed-column proof execution consumes the executor context timestamp through execute_transformation_expr_at(). | `scripts/check-determinism-proof-map.rs --self-test && scripts/check-determinism-proof-map.rs` |
| `streaming.progress.receipt-facts` | pipeline-execution | proof-grade | ExecutionFacts carries streaming_progress fields that receipts serialize with method, approximation, chunk row count, and unknown reason. | `cargo test -p seaglass-pipeline execution_receipt_records_caller_supplied_facts captured_file_metadata_facts_record_size_and_chunk_estimate unavailable_file_metadata_is_recorded_as_unknown_fact execution_receipt_records_unavailable_metadata_reason --lib` |
| `cache.replay-provenance.full-digest` | pipeline-execution | proof-grade | Cache replay validates typed artifact provenance with full-width BLAKE3 input/output digests while retaining u64 cache keys as lookup hints only. | `cargo test -p seaglass-pipeline artifact_provenance::tests executor::tests::proof_mode_cache_replay_records_explicit_facts_for_miss_and_hit executor::tests::stale_cache_provenance_digest_rejects_replay_and_names_field --lib` |
| `executor.performance-timers` | pipeline-execution | observational-only | Instant timers measure elapsed duration for logs/results and do not feed output, receipts, cache keys, or replay decisions. | `scripts/check-ambient-fact-boundary.rs --self-test && scripts/check-ambient-fact-boundary.rs` |
| `live-connectors.replay-proof` | testing | unsupported | Live connector/browser/P2P surfaces are bounded by readiness gates and are not deterministic replay proof by default. | `scripts/check-live-external-integration-gates.sh` |
