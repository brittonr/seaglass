# Operator audit receipts

Seaglass can write machine-readable audit receipts for pipeline runs. Use receipts when a batch job must be replayable, when cache behavior must be explained, or when an operator needs a handoff artifact for a failed run.

On Linux and Android, receipt publication replaces the destination with complete staged bytes, applies mode `0600`, and requires file and parent-directory synchronization. A required durability failure is not reported as success. See [CLI output publication](cli-output-publication.md) for platform limits and non-claims.

Receipts are JSON artifacts. They record semantic inputs, selected options, planner facts, engine policy, content digests, cache decisions, output digests, and failure metadata.

The default operator artifact remains JSON. Internally, already-redacted success and failure receipt DTOs can also produce canonical packed Preserves identity material. That identity is labeled with algorithm `blake3-256`, domain `seaglass.execution-receipt.v1`, and canonicalization `seaglass.preserves-packed.v2`. Preserves supplies deterministic bytes; the central content-identity crate still supplies the authoritative domain-separated BLAKE3 digest. No binary receipt is written unless a separate explicit output surface is added.

Canonicalization rejects unsupported receipt schema versions and material that still resembles credentials, tokens, cookies, raw rows, sensitive columns, absolute private paths, or raw URLs. This check reinforces the type-level receipt boundary; it does not make canonicalization a redaction engine. Callers must redact before requesting durable identity bytes.

Receipt builders replace credential-like assignments (including `X-API-Key=` and `PWD=`), mixed-case `Bearer`/`Basic` and `Cookie`/`Set-Cookie` header values, recognized raw-row and sensitive-column markers (`raw_row=` and `sensitive_column=`), raw URLs, and private paths in failure `error` and success/failure `diagnostics` with `redacted:sensitive_diagnostic` before returning public JSON DTOs; benign diagnostics remain available. Marker matching is ASCII case-insensitive, including within Unicode diagnostics. Ordinary labels such as `Basic Data Processing` remain publishable; recognizable Base64 Basic credentials remain forbidden. Both builders reject unsafe material in other receipt fields, including node labels, rather than publishing a receipt, and the refusal names the field's JSON path (`audit receipt contains non-redacted material: /nodes/0/node_name: raw URL is present`). File artifact identities are the exception: the authored relative path is published when the guard accepts it, and `blake3:<hex>` replaces any name the guard would refuse (an absolute path, a URL, or a Linux file literally named `C:/x.csv`), so a run whose input list names one still produces a receipt. Canonicalization and packed decoding repeat this check for externally supplied receipts. Arbitrary secrets without recognizable structure are not detected, so callers must keep receipt inputs free of raw authority.

Embedded POSIX, Windows-drive, and UNC paths are screened at whitespace, quote, and message-separator boundaries, including `input_path=/...` and `input:/...`. Relative paths such as `input.csv`, regex escapes (`\d+ \w+`), timestamps, and ordinary division diagnostics remain publishable. Screening borrows the diagnostic text and does not resolve paths against the filesystem.

Execution receipts use `schema_version = 3`. Version 2 introduced DataFrame content digests (node and final `output_digest` values) computed with domain `seaglass.dataframe.v1` and canonicalization `seaglass.dataframe-typed-columns.v1`: each scalar column is reduced to a chunk-layout-independent BLAKE3 digest of its typed values (null count and validity, little-endian native values with nulls zeroed, canonical NaN bits, length-prefixed strings and binaries) instead of the version 1 per-cell string rendering. Receipts store those digests without their canonicalization label, so DataFrame digests from version 1 and later receipts are not comparable; the exact encoding is documented on `seaglass_types::pipeline::node::dataframe_content_digest`. The published Nickel contract for the receipt shape is `seaglass-config-nickel/src/contracts/generated/receipt.ncl`; it is generated from the receipt DTO field lists and both fixtures under `seaglass-config-nickel/tests/fixtures/rust-derived-contracts/` are receipts from real runs (one success, one failure), so a field the executor writes without adding it to the derivation fails that suite. Version 3 adds `plan.csv_formula_policy = "escape"` to primary native and streaming CSV file sinks. The field is absent for non-CSV and provider sinks. The effective policy is fixed for these primary CSV sinks (no pipeline Preserve/Reject option), participates in the stable receipt run identity, and covers string-typed data cells only; CSV column headers are not neutralized by this policy.

A source-bounded streaming run never materializes its whole output table, so its
`output_digest` is not the `seaglass.dataframe-typed-columns.v1` whole-table digest:
it is a digest over the ordered per-chunk dataframe digests and row counts (domain
`seaglass.streamed-output.v1`), and the receipt's `diagnostics` says so. Two
different streamed outputs therefore have different `output_digest` values, the same
output repeats its digest, and the value does not equal an in-memory run's digest for
the same data. Because the chunks are part of the input, the digest also follows
`--streaming-chunk-size`: the same published bytes under a different chunk size
produce a different `output_digest`. For an identity that does not depend on the
layout, use `facts.file_artifacts`' `sink` entry, whose `digest` is the plain BLAKE3
of the published file (`b3sum out.csv`) and is identical for both chunk sizes.
Compare streamed receipts with streamed receipts.

`rejected_output` appears only when the run published rejected rows. It records `rows` and a
`digest` of the rejected table — the node columns plus `_seaglass_node`, `_seaglass_rules`, and
`_seaglass_row` — so a receipt can attest the artifact beside the primary output without
naming a path. Pipelines without a rejected output omit the field, and their run ids are
unchanged: the rejected digest participates in `run_id` only when the field is present.

The `plan.csv_formula_policy` field describes only the **primary** planned
native or streaming CSV file sink. `export_effects` separately lists observed
successful Export transformation publications, not merely configured exports.
Each entry identifies the execution position (`chunk_index`, `node_index`,
`node_id`, and enabled `transformation_index`), requested `format`, and
effective `csv_formula_policy` (for CSV bytes, otherwise omitted). Entries are
sorted by chunk, node, and transformation position even when scheduled nodes
finish in parallel; they contribute to the deterministic `run_id`. A memory
or non-CSV primary sink does not acquire a primary CSV policy just because an
Export transformation published CSV.

These entries are publication history, not an inventory of files still present:
an authorized later chunk can overwrite an earlier export at the same path.

Failure receipts also include any Export effects that were successfully
published **before** the failure: file writes cannot be rolled back when a
later transformation, validation, or primary sink fails. In a browser,
publication means the download trigger succeeded, not that a user saved
the file. An export that fails before publication is absent; absence does
not claim rollback of an attempted partial write. Direct effect-only
`ExportSink` calls do not create a pipeline receipt.

For a runnable fixture, use [`examples/audit-receipts/`](../examples/audit-receipts/). It contains a tiny `pipeline.ncl`, intentional `bad-pipeline.ncl`, `input.csv`, and copyable CLI/headless/cache/failure commands.

For the cross-crate taxonomy that separates replay-safe semantic facts from shell convenience wrappers, see [Deterministic execution boundary](deterministic-execution-boundary.md).

## API map for replay-safe timestamps

Audit and replay evidence always needs a caller-owned semantic timestamp. Use this map before choosing an execution surface:

| Surface | Replay/audit-safe usage | Compatibility usage |
| --- | --- | --- |
| CLI (`seaglass-cli`) | Provide `--audit-receipt` and `--execution-timestamp <RFC3339>`. | Omit `--audit-receipt` for normal ad hoc runs. |
| Headless (`seaglass-run`) | Provide `--audit-receipt`, `--report-json`, and `--execution-timestamp <RFC3339>`. | Use for non-evidence batch runs only when no replay claim is made. |
| Embedded runtime (`execute_in_memory`, `execute_file`) | Pass `ExecutionOptions { execution_timestamp: Some(fixed_utc), require_explicit_execution_timestamp: true, ..Default::default() }`. | `ExecutionOptions::default()` is a convenience path and must not be treated as byte-identical replay evidence. |
| Direct pipeline executor (`execute_pipeline_with_options`) | Use the same option pair as embedded runtime, or call an explicit `_at` helper where available. | Ambient/default options remain compatibility behavior for shell/demo callers. |

If replay/audit mode requires an explicit timestamp and the caller omits it, execution fails closed before producing a success receipt. That failure is intentional: it prevents silently mixing audit evidence with wall-clock compatibility behavior.

## CLI replay receipt

Use the full CLI when you need byte-identical replay receipts. The CLI exposes both `--audit-receipt` and `--execution-timestamp`, so the shell-captured semantic time can be fixed explicitly.

```bash
cargo run -p seaglass-cli --bin seaglass-cli -- \
  -p pipeline.ncl \
  -i input.csv \
  -o output.csv \
  --audit-receipt receipt-1.json \
  --execution-timestamp 2026-05-05T00:00:00Z \
  --no-lazy
```

For a deterministic replay check, remove or rotate the output file, then rerun the same command with a second receipt path:

```bash
rm -f output.csv
cargo run -p seaglass-cli --bin seaglass-cli -- \
  -p pipeline.ncl \
  -i input.csv \
  -o output.csv \
  --audit-receipt receipt-2.json \
  --execution-timestamp 2026-05-05T00:00:00Z \
  --no-lazy
cmp receipt-1.json receipt-2.json
```

The output policy rejects accidental overwrites, so remove `output.csv` between fixed replays unless the caller has explicitly chosen an overwrite-safe workflow.

## CLI cache evidence

Use cache receipts when an operator must prove a cache miss on the first run and a cache hit on replay.

```bash
cargo run -p seaglass-cli --bin seaglass-cli -- \
  -p pipeline.ncl \
  -i input.csv \
  -o output.csv \
  --enable-cache \
  --cache-dir cache-store \
  --audit-receipt cache-receipt-1.json \
  --execution-timestamp 2026-05-05T00:00:00Z

rm -f output.csv
cargo run -p seaglass-cli --bin seaglass-cli -- \
  -p pipeline.ncl \
  -i input.csv \
  -o output.csv \
  --enable-cache \
  --cache-dir cache-store \
  --audit-receipt cache-receipt-2.json \
  --execution-timestamp 2026-05-05T00:00:00Z
```

Expected receipt fields:

- First receipt: `cache_hits = 0`, `cache_misses = 1`.
- Second receipt: `cache_hits = 1`, `cache_misses = 0`.
- Both receipts: matching `pipeline_digest` and `output_digest`.
- Both receipts: `options.enable_cache = true`.
- Both receipts: `diagnostics` contains `polars_engine_policy=in_memory;polars_streaming_overrides=reject_enabled`.
- Both receipts: the semantic `execution_timestamp` comes from `--execution-timestamp`; live cache storage timestamps are not receipt fields and are not typed artifact provenance.

Native cache storage may still record entry timestamps for TTL, age, cleanup, and statistics maintenance. Those wall-clock values are storage-owned convenience metadata. Replay/cache evidence uses explicit executor timestamps and receipt counters instead.

### Cache replay mismatch diagnostics

Cache replay is now fail-closed against typed artifact provenance. A cache entry is reusable only when its recorded provenance matches the expected artifact kind, pipeline fingerprint, node fingerprint, input fingerprint, output fingerprint, schema fingerprint, report type, and execution-options fingerprint for the current run.

When a persisted cache entry was produced by a different pipeline, input, schema, report kind, or execution-option set, the executor rejects the replay and recomputes the node instead of returning stale data. Operator logs name the rejected node and include a structured diagnostic like:

```text
cache replay rejected because typed artifact provenance mismatched
artifact provenance mismatch for schema.fingerprint: expected <expected>, actual <actual>
```

Treat this as a regeneration signal, not as cache corruption by default:

1. Confirm the current run intentionally changed the named field. Common benign causes are edited transformations, changed input files, type/schema changes, validation/report changes, or toggled execution options.
2. Re-run the pipeline normally and let Seaglass populate a fresh cache entry under the same `--cache-dir`.
3. If the mismatch persists after a successful regeneration, rotate or remove the affected `--cache-dir` and keep the mismatch diagnostic with the run receipt for investigation.
4. Do not force-reuse the old artifact. The mismatch means Seaglass could not prove the payload matches the requested run context.

A provenance mismatch may turn an expected cache hit into a miss, so cache evidence should compare both receipt counters and diagnostics. A safe regeneration run is expected to produce `cache_misses > 0`; a later unchanged replay may return to `cache_hits > 0` once fresh provenance is stored.

## Headless runner receipts

Use `seaglass-run` in CI or batch automation. It can write a receipt artifact and a compact JSON status document in the same run.

```bash
cargo run -p seaglass-cli --bin seaglass-run -- \
  -p pipeline.ncl \
  -i input.csv \
  -o output.csv \
  --audit-receipt headless-receipt.json \
  --execution-timestamp 2026-05-05T00:00:00Z \
  --report-json headless-summary.json
```

The status document carries the cache counters (`cache_hits`, `cache_misses`)
and the validation totals and whether the recorded details are complete: `validation_errors`, `validation_warnings`,
`validation_details_truncated`, `validation_errors_omitted`, and
`validation_warnings_omitted`. A collection limit
(`validation.max_errors_count`/`max_warnings_count`) stops the details while the
totals keep counting, so a summary with `validation_warnings: 3` and
`validation_warnings_omitted: 1` recorded two warning details. On failure the
omitted counts are `null` (the failure receipt keeps the totals and the
truncation flag only).

The status document includes receipt metadata so a scheduler can locate the artifact without parsing human logs:

```json
{
  "receipt": {
    "available": true,
    "kind": "success",
    "path": "headless-receipt.json"
  }
}
```

On execution failures, `seaglass-run` writes a failure receipt when `--audit-receipt` is present and reports receipt identity in `--report-json`:

```bash
cargo run -p seaglass-cli --bin seaglass-run -- \
  -p bad-pipeline.ncl \
  -o output.csv \
  --audit-receipt failure-receipt.json \
  --execution-timestamp 2026-05-05T00:00:00Z \
  --report-json failure-summary.json
```

Expected failure metadata:

```json
{
  "receipt": {
    "available": true,
    "kind": "failure",
    "path": "failure-receipt.json"
  }
}
```

- `failure-receipt.json.schema_version = 3`.
- `failure-receipt.json.failed_phase` is `validation` or `execution`.
- `failure-receipt.json.pipeline_digest.hex` is the receipt identity used by status summaries and browser handoff.
- `failure-summary.json.receipt.kind = "failure"`.
- `failure-summary.json.receipt.id` equals `failure-receipt.json.pipeline_digest.hex`.
- `failure-summary.json.receipt.failed_phase` equals `failure-receipt.json.failed_phase`.

## Headless runner caveats

`seaglass-run` exposes the same receipt replay controls needed by automation:

- It supports `--audit-receipt`, `--report-json`, `--enable-cache`, `--cache-dir`, `--execution-timestamp`, `--enable-streaming`, `--no-lazy`, and `--verbose`. `--verbose` prints the plan decisions to stderr (`Plan: scheduler=... sink=... materialization=... streaming=...`, plus `Plan downgraded: <reason>`), because the runner installs no tracing subscriber and the CLI's info lines are invisible there. When `--enable-streaming` is requested but source-bounded streaming is not selected, it also prints `Plan: streaming fallback: <reason>` (for example a barrier transformation that falls back to chunked-output compatibility).
- If you need `--skip-unchanged`, `--enable-type-inference`, `--dry-run`, `--show-data-preview`, `--profile`, `--validate-contracts`, `--track-memory`, `--enable-memory-budget`, `--memory-budget-mb`, `--enable-parallel`, `--parallel-threads`, `--streaming-chunk-size`, or `--streaming-threshold-mb`, use `seaglass-cli` instead; those controls remain compatibility-only.
- `--report-json` is written for a failure the runner can classify, including a missing input file (exit 2) and a parse or configuration error (exit 3). Its `receipt` block describes the receipt **artifact**: `available` is `false` with an `unavailable_reason` when the failure happened before the core receipt boundary, and `path` names the receipt file only when `--audit-receipt` asked for one (it stays `null` otherwise).
- `--audit-receipt` requires explicit `--execution-timestamp` so success and failure receipts remain replayable instead of silently capturing wall time.
- Use a stable `--cache-dir` when byte-identical CI replay receipts include cache evidence.

## CI artifact retention checklist

When `seaglass-run` is used from CI, keep the status JSON and receipt JSON together as job artifacts. The status JSON is the scheduler index; the receipt JSON is the audit identity.

Recommended artifact layout:

```text
artifacts/seaglass/
  summary.json
  receipt.json
  output.csv
```

Minimum CI command shape:

```bash
mkdir -p artifacts/seaglass
cargo run -p seaglass-cli --bin seaglass-run -- \
  -p pipeline.ncl \
  -i input.csv \
  -o artifacts/seaglass/output.csv \
  --audit-receipt artifacts/seaglass/receipt.json \
  --execution-timestamp 2026-05-05T00:00:00Z \
  --report-json artifacts/seaglass/summary.json
```

Retention rules:

- Upload `artifacts/seaglass/summary.json` and `artifacts/seaglass/receipt.json` on success and failure.
- Upload `artifacts/seaglass/output.csv` only when the job succeeds and the data-handling policy allows it.
- Preserve `summary.json.receipt.path`, `summary.json.receipt.kind`, and `summary.json.receipt.id` so operators can locate the matching receipt without reading logs.
- Do not upload raw input files unless the pipeline owner's data policy allows it; receipt digests are usually enough for audit identity.
- Use the fixed CLI replay path with `--execution-timestamp` when byte-identical replay receipts are required by release evidence.

## Receipt fields operators should preserve

When filing an incident, attaching evidence to a ticket, or comparing two runs, preserve these fields:

- `schema_version`.
- `run_id` for success receipts.
- `execution_timestamp` when present.
- `pipeline_digest.hex`.
- `output_digest.hex` for success receipts.
- `cache_hits` and `cache_misses`.
- `options.enable_cache`.
- `facts` and planner summaries when diagnosing replay differences.
- `diagnostics`, including the fixed Polars engine policy.
- `failed_phase` and `error` for failure receipts.

Do not paste raw data files or unrelated logs when the receipt digest is enough. The receipt is the audit identity; raw payload sharing should follow the operator's data-handling policy.

## Regression coverage

The operator examples above are guarded by `seaglass-cli/tests/audit/receipt/acceptance.rs`:

- `cli_fixed_timestamp_receipts_replay_byte_identically` proves fixed CLI replay receipts are byte-identical.
- `headless_status_report_points_to_written_success_receipt` proves headless status JSON points at the written receipt.
- `headless_validation_failure_writes_failure_handoff_artifacts` proves headless pre-execution validation failures write structured failure receipts and do not write final output.
- `headless_output_policy_failure_does_not_report_success_receipt` proves output-policy failures are reported as output errors without mislabeling a successful core execution receipt as a completed handoff.
- `cli_and_headless_cache_receipts_record_same_miss_then_hit_identity` proves cache miss/hit evidence is preserved across CLI and headless surfaces.
- `cli_and_headless_failure_receipts_preserve_same_failure_identity` proves failure phase and digest parity across CLI and headless surfaces.
- `browser_projection_retains_cli_failure_receipt_identity` proves browser-safe handoff preserves the failure receipt identity.

The engine-policy tests also prove that each active Polars streaming override fails before collection. See [Polars engine policy](polars-engine-policy.md).
