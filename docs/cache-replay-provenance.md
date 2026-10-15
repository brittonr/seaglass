# Cache replay provenance

Cache lookup keys (`node_id`, `input_hash`, `config_hash`) are compatibility lookup hints. Proof-mode replay evidence comes from explicit execution facts and typed artifact provenance.

Proof-grade cache replay uses:

- caller-supplied `execution_timestamp` and `ExecutionFacts`;
- pipeline, node, and execution-options content fingerprints;
- typed artifact provenance with full-width `blake3-256` input/output digest fields;
- schema provenance and output digest checks;
- structured rejection diagnostics such as `cache.<node>.input_fingerprint.digest_hex`.

Storage maintenance remains storage-owned:

- cache entry `timestamp` / `timestamp_secs` for TTL and eviction;
- cache size, cleanup, hit/miss counters, and stats timestamps;
- browser/native timestamp wrappers used to maintain cache storage.

Those maintenance values may appear in cache metadata or operator stats, but audit receipts must not treat them as replay proof. Receipts expose cache hits/misses and node cache lookup hints for observability; proof-mode receipts also carry `options.proof_mode=true` and the explicit semantic timestamp.
