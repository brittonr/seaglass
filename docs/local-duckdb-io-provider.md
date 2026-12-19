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

The source response returns a bounded Parquet payload plus an execution receipt. Receipt endpoint material includes hashed database/query identity, row count, byte count, the DuckDB versions described in [DuckDB versions and storage](#duckdb-versions-and-storage), schema/data hashes, and used capabilities without exposing unrestricted host authority.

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

The sink request input must be an inline bounded Parquet payload. `overwrite` creates or replaces the destination table; `append` inserts into an existing table, matching payload columns to table columns by name (`INSERT INTO ... BY NAME`), so column order does not matter. Before inserting, `append` compares the payload's column names with the table's, exactly and case-sensitively, inside the write transaction; a payload with a missing, extra, or duplicated column is refused with `LocalDuckDbError::AppendColumnSetMismatch` (surfaced as a `LocalEndpointDenied` naming the differing columns) and no row is written. Column types still have to cast to the table's types; a failed cast rolls the transaction back.

The sink receipt records hashed database/table identity, write mode, row/byte counts, the DuckDB versions described below, schema/data hashes, and used capabilities.

## DuckDB versions and storage

Both receipts end their endpoint material with `duckdb_library=<version>;storage_version=<version>`:

- `duckdb_library` is the bundled DuckDB library version (`PRAGMA version`), for example `v1.5.5` for the locked `duckdb` crate `1.10505.0`.
- `storage_version` is the opened database file's storage version as DuckDB reports it (`duckdb_databases().tags['storage_version']`), for example `v1.0.0+`.

The provider reads both values right after opening the database, before it reads or writes table data. Both must be plain version tokens (ASCII letters, digits, `.`, `+`, `-`; at most 32 bytes); anything else, or a missing value, fails the request with `LocalDuckDbError::VersionFactUnavailable` instead of writing unexpected text into the receipt.

The storage version of a database file the provider creates is connector policy, not a library default. `LocalDuckDbIoProvider::new` uses `LOCAL_DUCKDB_DEFAULT_STORAGE_VERSION` (`LocalDuckDbStorageVersion::V1_0_0`, reported as `v1.0.0+`, readable by DuckDB 1.0 and later); `with_storage_version(...)` selects `V1_2_0` through `V1_5_0` explicitly. The provider applies it as DuckDB's `storage_compatibility_version` on every open, which DuckDB uses only when it creates the file: an existing file keeps the version in its header and is never upgraded or downgraded by the provider. A `duckdb` crate bump therefore cannot change the format of new files without a change to this constant.

Opening a file whose storage version the bundled library cannot read fails with a typed diagnostic instead of DuckDB's raw message:

- `LocalDuckDbError::StorageVersionNumberUnreadable { file_version_number, readable_min, readable_max }` when the file header's storage version number is outside the bundled library's readable range (DuckDB: "Trying to read a database file with version number ...");
- `LocalDuckDbError::StorageCompatibilityTooNew` when the database header's storage compatibility version is newer than the library supports (DuckDB: "file was written with a storage version greater than the latest version supported ...").

Both surface as `LocalEndpointFailed` with a reason starting `unreadable DuckDB storage version`, naming the remedy (export with the DuckDB release that wrote the file, or use a Seaglass build whose DuckDB reads it) and not the file path. `classify_duckdb_storage_version_error` exposes the same classification for hosts that open DuckDB files themselves. The provider tests forge both header fields (with DuckDB's header checksum recomputed) in files created at test time and assert the typed result from a real open.

### Before upgrading the `duckdb` crate to 2.x

Do not bump the `duckdb` dependency across a major DuckDB release as a routine update. Before upgrading to a 2.x crate:

- [ ] Re-run the DuckDB differential SQL suite in `seaglass-sql` (the `duckdb_differential` test and the `*_duckdb.rs` comparison tests, such as `aggregates_duckdb`, `windows_duckdb`, and `date_functions_duckdb`) against the new crate, and record every changed expectation, with the DuckDB behavior change behind it, in the upgrade change.
- [ ] Confirm `LOCAL_DUCKDB_DEFAULT_STORAGE_VERSION` and the `LocalDuckDbStorageVersion` values are still accepted by `storage_compatibility_version`, and that the reported tags in `reported_tag()` still match `duckdb_databases().tags['storage_version']`.
- [ ] Re-run `cargo nextest run -p seaglass-connector-duckdb`; the forged-header tests pin DuckDB 1.5's header layout, checksum, and version-mismatch messages, so a failure there means the diagnostic classification must be updated, not deleted.
- [ ] Record the new `duckdb_library` value receipts will carry.

## Pipeline boundary dispatch

Pipeline shell code should use the provider endpoint dispatch seam rather than calling provider internals directly:

- `seaglass_registry_model::ProviderEndpointPolicy` carries ABI limits and host-approved capabilities.
- `dispatch_pipeline_source(...)` builds and submits a `SourceRequest`.
- `dispatch_pipeline_sink(...)` builds and submits a `SinkRequest`.
- `seaglass_registry_model::ProviderEndpointDispatcher` abstracts the concrete provider.
- `seaglass_registry_model::ProviderEndpointHost` owns source admission and sink authority facts; its `ProviderHostCapability` is supplied by the caller, never reconstructed from durable endpoint requests.
- `seaglass_registry_model::ProviderHostError` distinguishes invalid configuration from authority/resource-boundary violations. Pipeline execution maps these categories without weakening either rejection.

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
