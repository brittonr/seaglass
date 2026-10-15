# seaglass-transformations

Compatibility facade for the legacy transformation API.

## Direct import paths

Use narrower crates for new code:

- `seaglass_registry_model` — backend-neutral metadata structs such as `TransformationMetadata`, `ParameterDef`, `ParameterType`, and category/output-mode enums.
- `seaglass_transform_registry` — backend-neutral metadata registry behavior, deterministic inventory helpers, provider traits, and registry errors.
- `seaglass_transform_polars` — Polars `Expr` builders, SQL lowering adapters, backend execution helpers, and built-in Polars transformation families.
- `seaglass_transformations` — legacy global registry, initialization, and compatibility re-exports for callers not migrated yet.

Keep metadata-only UI/config code on `seaglass_registry_model` or `seaglass_transform_registry`. Use `seaglass_transform_polars` only when code executes or builds Polars expressions.
