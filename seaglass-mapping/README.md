# seaglass-mapping

Compatibility facade for legacy mapping parser, bridge, and executor imports.

## Direct import paths

Use narrower crates for new code:

- `seaglass_mapping_core` — pipeline-free mapping schema parsing, core validation, template generation, and schema field extraction helpers.
- `seaglass_mapping_runtime` — Polars `DataFrame` execution for validated mapping documents and transformation-registry-backed expression generation.
- `seaglass_mapping` — legacy facade that keeps old parser, bridge, executor, and type re-exports stable while callers migrate.

Keep config/UI validation code on `seaglass_mapping_core`. Use `seaglass_mapping_runtime` only at shell/runtime boundaries that execute data mappings.
