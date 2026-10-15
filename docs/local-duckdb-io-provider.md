# Local DuckDB I/O provider

Status: static-native local-only provider, not a production connector catalog.

The local DuckDB provider is the first database-shaped source/sink provider behind the Seaglass provider endpoint dispatch seam. It is intended for bounded local workflows and connector-runtime proof, not for browser DuckDB-Wasm, MotherDuck, HTTPFS/S3, remote DuckDB, credentials, or network-backed catalogs.

## Provider manifest

- Provider: `seaglass-local-duckdb`
- Adapter: static native
- Source endpoint: `read_local_duckdb`
- Sink endpoint: `write_local_duckdb`
- Required source capabilities:
  - `SourceRead`
  - `FilesystemRead`
- Required sink capabilities:
  - `SinkWrite`
  - `FilesystemWrite`
- Data plane: bounded Parquet payloads

## Host authority model

The host creates `LocalDuckDbIoProvider` with a provider root, ABI limits, and allowed capabilities. Requests may only name database paths relative to that root.

The provider rejects these before opening or writing a database:

- absolute database paths;
- `..` or nested path components outside normal relative path segments;
- missing source/sink capabilities;
- non-Parquet data-plane formats;
- oversized payloads under the configured ABI limits;
- mutation, multi-statement, extension-loading, or network-oriented source SQL;
- unknown sink write modes.

## Source request parameters

Required:

- `database_path`: relative path under the provider root.
- `format`: `parquet`.
- one of:
  - `table`: simple DuckDB table identifier, or
  - `query`: constrained single-statement read-only query.

Example source parameters:

```json
{
  "database_path": "db/source.duckdb",
  "table": "input",
  "format": "parquet"
}
```

Example read-only query parameters:

```json
{
  "database_path": "db/source.duckdb",
  "query": "SELECT id, name FROM input WHERE id > 0",
  "format": "parquet"
}
```

The source response returns a bounded Parquet payload plus an execution receipt. Receipt endpoint material includes hashed database/query identity, row count, byte count, schema/data hashes, and used capabilities without exposing unrestricted host authority.

## Sink request parameters

Required:

- `database_path`: relative path under the provider root.
- `table`: simple DuckDB table identifier.
- `format`: `parquet`.
- `write_mode`: `append` or `overwrite`.

Example sink parameters:

```json
{
  "database_path": "db/sink.duckdb",
  "table": "output",
  "format": "parquet",
  "write_mode": "overwrite"
}
```

The sink request input must be an inline bounded Parquet payload. `overwrite` creates or replaces the destination table; `append` inserts into an existing compatible table.

The sink receipt records hashed database/table identity, write mode, row/byte counts, schema/data hashes, and used capabilities.

## Pipeline boundary dispatch

Pipeline shell code should use the provider endpoint dispatch seam rather than calling provider internals directly:

- `ProviderEndpointPolicy` carries ABI limits and host-approved capabilities.
- `dispatch_pipeline_source(...)` builds and submits a `SourceRequest`.
- `dispatch_pipeline_sink(...)` builds and submits a `SinkRequest`.
- `ProviderEndpointDispatcher` abstracts the concrete provider.

The focused integration rail is:

```bash
RUSTC_WRAPPER= \
CARGO_BUILD_RUSTC_WRAPPER= \
RUSTC_BOOTSTRAP=1 \
CARGO_TARGET_DIR=/home/brittonr/.cargo-target-io-plugin \
cargo test -p seaglass-pipeline --test provider_boundary \
  pipeline_boundary_dispatches_local_duckdb_source_and_sink_provider
```

For provider-local positive and negative coverage:

```bash
RUSTC_WRAPPER= \
CARGO_BUILD_RUSTC_WRAPPER= \
RUSTC_BOOTSTRAP=1 \
CARGO_TARGET_DIR=/home/brittonr/.cargo-target-io-plugin \
cargo test -p seaglass-connector-duckdb --lib
```

## Boundaries that remain unsupported

This provider does not claim support for:

- production connector catalog breadth;
- credential references;
- network access;
- DuckDB extensions such as HTTPFS;
- S3, MotherDuck, remote DuckDB, or external catalogs;
- browser/Node DuckDB-Wasm;
- schema discovery APIs beyond the current source/sink request/receipt path;
- incremental reads, retries, idempotent transactions, or conflict handling.

Those need separate OpenSpec changes before implementation.
