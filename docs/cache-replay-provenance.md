# Cache replay provenance

Cache lookup keys (`node_id`, `input_hash`, `config_hash`) are compatibility lookup hints. Proof-mode replay evidence comes from explicit execution facts and typed artifact provenance.

Proof-grade cache replay uses:

- caller-supplied `execution_timestamp` and `ExecutionFacts`;
- pipeline, node, and execution-options content fingerprints;
- typed artifact provenance with `blake3-256` digests of executor `u64` input/output lookup hints (not full-width DataFrame content digests);
- schema provenance and recomputed output-hint checks;
- structured rejection diagnostics such as `cache.<node>.input_fingerprint.digest_hex`.

The public direct-DAG entry point (`execute_nodes_in_order_at`) computes the pipeline behavior identity once per traversal when an external cache is enabled. It writes the same cache-entry typed provenance as the planned orchestrator, including the node and execution-options fingerprints, schema, and output hash hint. On a lookup hit, it recomputes the supported DataFrame's `u64` hash hint and compares the resulting typed provenance with the stored record before marking the node cached. Missing or mismatched provenance (including altered payload rows with unchanged metadata) is a cache miss: the node executes normally and the new supported output replaces the stale entry. The run summary follows the same rule — a rejected entry counts in `miss(es)`, never in `hit(s)`, because nothing was replayed. The pipeline fingerprint covers `io`, so changing only the declared output path or a CSV option rejects the stored entry once and rewrites it. Valid entries replay without a rewrite. If behavior identity or a supported input/output hash cannot be computed, external replay/write is bypassed rather than inventing a proof hash.

Native and web cache adapters persist typed provenance alongside their storage metadata but do not expose the historical `output_hash` metadata as a separate `CacheArtifact` field; replay must check the recomputed payload hash hint against provenance, not trust the lookup tuple alone. This is a check of the existing truncated executor hash ABI, not a full-width DataFrame content proof. Existing cache entries without typed provenance are intentionally recomputed on first access.

A direct-DAG cache port that reports a corrupt artifact or returns a table that cannot be decoded is treated as a miss and recomputed. The native adapter likewise treats a missing artifact or a positively identified malformed Parquet format/decode error as corrupt, then recomputes and replaces the artifact. Filesystem read failures, including I/O errors from the Parquet reader, remain operational adapter errors and propagate to the caller; valid native artifacts still replay without rewriting. An `Unavailable` outcome or other operational cache adapter error also propagates. The index (`cache_metadata.json`) follows the same rule: a corrupt or unreadable index is a read failure, so `--enable-cache` exits 3 with `Failed to read cache metadata: ...` rather than starting from an empty cache; delete the cache directory to recover.

Storage maintenance remains storage-owned:

- cache entry `timestamp` / `timestamp_secs` for TTL and eviction;

The native cache is bounded and expires entries. `seaglass-cli --enable-cache`
uses `--cache-dir` (default `.seaglass_cache`, created when missing), keeps at
most 1000 MB (least-recently-used entries are removed after a write that
pushes the cache over the limit), and treats an entry older than 86,400 seconds
as a miss without deleting it. A pre-Unix-epoch `--execution-timestamp` is
refused while the cache is enabled (`execution_timestamp must be at or after
the Unix epoch for deterministic cache replay`) because TTL accounting needs a
nonnegative timestamp; without the cache the same timestamp is accepted.
- cache size, cleanup, hit/miss counters, and stats timestamps;
- browser/native timestamp wrappers used to maintain cache storage.

Those maintenance values may appear in cache metadata or operator stats, but audit receipts must not treat them as replay proof. Receipts expose cache hits/misses and node cache lookup hints for observability; proof-mode receipts also carry `options.proof_mode=true` and the explicit semantic timestamp.

Clock-sensitive nodes (including SQL `CURRENT_DATE`, `CURRENT_TIMESTAMP`, and `NOW`) do not use in-memory skip or external cache replay/write. The lookup key and typed provenance do not identify the execution timestamp, so TTL timestamps alone cannot prove safe reuse even when `skip_unchanged` is disabled. Deterministic nodes retain their normal cache-hit behavior.

Eager Join cache keys include both the primary and right-hand input content; a changed right input cannot replay an old joined output. SQL nodes with nonempty `additional_tables` bypass in-memory skip and external cache replay/write because those registered upstream tables are not represented by the primary input cache key. A pre-Unix-epoch semantic execution timestamp is valid when cache storage is unused (including clock-sensitive nodes that bypass an enabled cache); cache lookups/writes and storage statistics still require a nonnegative timestamp for TTL accounting.

Public incremental `RunPipelineCommand` resolves an enabled Join's `join_source` from the current right-hand node output, its `ConditionalSplit` unmatched output, or the original input. Its successful-run stamp tracks the right-hand frame allocation: unchanged inputs reuse the joined output, while a replaced right-hand frame reruns the Join. If the right-hand source fails, Run skips the Join and its dependents instead of using retained frames; direct one-node reapply also refuses a failed source.

Nodes with enabled file-backed `Mapping` transformations read `mapping_path` at execution time. Their path fingerprint does not represent file contents, so neither in-memory skip nor external cache replay/write is eligible; changing the file is observed on the next run. Inline mappings remain eligible for deterministic cache hits because their content is part of the transformation parameters.

Eager in-memory skip and external cache lookup/write require a canonical digest for every input (including both sides of a Join) and the materialized output. Unsupported DataFrame dtypes never receive the legacy zero-valued cache hint: affected nodes execute normally without reusable cache keys; a valid empty frame still has a cache identity. A transformation that removes an unsupported input column can still produce a supported output and a valid receipt. An unsupported final output continues to fail typed audit receipt construction rather than receiving a substitute proof digest.

External cache artifacts contain node output rows, not validation findings. Nodes with active validation rules cannot replay those artifacts. If a rule is removed through the node mutation API, the next eligible cache hit retains the rows but replaces any earlier validation report with an empty current-run report; execution receipts therefore do not report violations from a removed rule.

Non-streaming checkpoint plans preserve capability materialization barriers as well as SQL `additional_tables` source barriers. For example, an intermediate SQL query that reads a referenced node retains its materialized output even when the final sink is in-memory and streaming was not requested.
