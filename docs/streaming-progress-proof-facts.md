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
