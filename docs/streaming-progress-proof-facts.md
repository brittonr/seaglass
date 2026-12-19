# Streaming progress proof facts

Streaming progress shown in proof-mode receipts is derived from explicit `ExecutionFacts.streaming_progress`, not from live UI progress callbacks.

Recorded fields:

- `source_byte_count`: byte metadata captured by the shell when available;
- `row_count`: exact row count when the caller can supply one;
- `chunk_row_count`: configured chunk size in rows, rejected when zero;
- `estimate_method`: `byte_metadata`, `row_count`, `unknown`, or `not_supplied`;
- `approximate`: true for byte-based estimates, false for exact row counts and unknowns;
- `unknown_reason`: required for unknown/not-supplied proof facts and serialized into receipts as a diagnostic-safe explanation.

Live streaming estimates remain compatibility/operator information unless copied into `ExecutionFacts` before proof-mode execution.

## Source-bounded file-sink results

When planning selects `source_bounded` streaming with a file output sink, the durable result is the sink artifact. `ExecutionResult.output` is an empty compatibility table rather than a reconstructed full output. Callers should read `ExecutionResult.output_contract`; `SourceBoundedFileSink` reports artifact identity, row count, chunk count, schema columns, bounded preview row count, and a deterministic omitted-full-output reason. Memory execution and `chunked_output_compatibility` continue to return complete in-memory output tables.

Source-bounded CSV input uses a persistent RFC 4180 record reader rather than
reopening and rescanning the source for each chunk. Its first 100 data records
pin the inferred schema; later incompatible values fail. Explicit `.jsonl` or
`.ndjson` sources with matching `.jsonl`/`.ndjson` sinks use a separate
newline-aware NDJSON reader and an appendable staged writer. The first 100
complete JSON objects pin that schema. Each physical line must contain one
JSON object: blank lines, unknown fields after the sample, and incompatible
value types fail with the line number. Escaped newlines inside JSON strings
remain within a single record. The eager reader for the same matching pair
skips a blank line instead of refusing it, so a file with one loads in memory
and fails when streamed (`NDJSON line 2 is empty; expected one JSON object`);
both readers publish one JSON object per line. Generic `.json` paths retain the
existing array-document/compatibility behavior, not the line protocol.

For one Parquet source and matching Parquet sink, the executor admits the
footer's declared byte length against `max_chunk_memory_mb` before reading
it, then reads that footer once and moves row-group metadata into a
forward-only queue. Each group is checked against configured chunk rows
(also capped by the sink's per-chunk row limit), plus both encoded and
uncompressed byte totals against `max_chunk_memory_mb`, before its columns
are decoded. Groups exceeding either bound fail rather than being split into
a rescanning slice. The reader injects just that group's metadata into
Polars' public reader while keeping the original file offsets and handle;
it does not use `with_slice` or the Polars streaming engine. Footer metadata
scales with group count but its encoded size is bounded before parsing.

NDJSON admission rejects a physical record above 8 MiB **before** buffering
the entire line; the 100-record schema sample is capped at 16 MiB and each
encoded input chunk at 64 MiB. The record limit includes its line ending.
Configured chunk rows can yield smaller chunks when the byte budget is
reached. Empty NDJSON input cannot infer a schema and fails explicitly.
Each admitted chunk is parsed and executed in memory. Validation fail/stop
policy is enforced before that chunk reaches its sink; receipts and decision
reports retain exact per-node warning/error counts across chunks, while the
returned validation report retains at most 64 detailed examples of each kind
per node. Its omitted counts, condition totals, and receipt truncation flag
distinguish samples from totals. Failed runs discard staged output rather
than publishing a partial file. Configured CSV input/output delimiters must
be single-byte (other than CSV quoting or line-ending characters).

Memory is bounded by configured chunk rows, the CSV 100-record sample and its
largest individual CSV record, or the NDJSON 8 MiB record/16 MiB sample/
64 MiB encoded-chunk admission bounds, or one admitted Parquet row group's
declared encoded and uncompressed bytes, plus per-chunk Polars/validation
allocations and 64 retained findings of each kind per node (plus condition
counters). These are input admission bounds, **not** a fixed-byte process
memory ceiling: decoded columns, malformed Parquet metadata, Polars
allocations, expensive transformations, and CSV records can exceed them.
Staged output grows on disk, not in the retained in-memory output table.

Streaming sinks reject an existing destination before execution; failed runs
never replace that file. An existing staging path is also rejected without
deleting it; only this execution's own stage is eligible for cleanup.
Source-bounded CSV, NDJSON, and Parquet writers flush and sync their staged
files (Parquet writes all row groups into one batched writer and finishes its
footer), derive receipt digest facts from staged bytes
under the final artifact identity, build the result contract and receipt,
then atomically commit last. Validation, parsing, receipt, or commit failures
discard only this run's stage without publishing a partial target. Digest
capture uses a bounded buffer and its independent 64 MiB artifact budget:
larger sink files disclose an unavailable digest rather than claiming one.
Compatibility writers retain their existing finalize lifecycle.

This bounded mode requires exactly one CSV source and CSV sink, one explicit
`.jsonl`/`.ndjson` source and matching line-protocol sink, or one Parquet
source and Parquet sink, with no barrier transformations. Cache replay and
memory tracking select compatibility mode. Before compatibility whole-file
CSV/Parquet/JSON reads, the executor admits all configured source files
against the caller's input byte budget (64 MiB by default), rejecting
oversized/aggregate input before materializing it. This admission bounds
source file bytes, not decoded Parquet/JSON expansion or transformation
memory; `--enable-streaming` alone is not an out-of-core guarantee. The
legacy `StreamingDataSource` CSV, Parquet, and JSON adapters observe all
bytes and build in-memory frames, so they are not substitutes for bounded
sources. The compatibility Parquet chunk writer retains/reassembles chunks
at finalization; only the source-bounded Parquet pair uses the staged
incremental writer. Polars' streaming engine remains disabled. Whole-source
operations such as sorting and joins still need external spill or an explicit
in-memory compatibility decision.

## 2026-10-05 bounded Parquet change

The Parquet-to-Parquet pair now uses the source-bounded planner mode only for
one file source, one file sink, no cache replay or memory tracking, and no
barrier transforms. The reader admits the footer and then each row group
before decoding; it rejects a group exceeding configured rows, the sink's
per-chunk rows, or configured encoded/uncompressed bytes. It never splits
groups with `with_slice`. The bounded sink appends row groups to one staged
file and writes its footer before sync, receipt/digest construction, and
last-step publication. Compatibility paths and nonmatching format pairs
remain whole-input/chunked-output compatibility, not out-of-core Parquet.
