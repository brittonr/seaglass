# Local SQLite connector

Status: static-native local-only provider (`sqlite-local` in `docs/fixtures/connector-catalog/planned-catalog.ncl`), not a production connector. It has filesystem authority only: no network, no credentials, no libSQL/Turso, rqlite, `ATTACH`, extension loading, virtual tables, upsert, or browser/WASM build.

The crate is `seaglass-connector-sqlite`. It follows the local DuckDB provider (`docs/local-duckdb-io-provider.md`): a host-approved root, explicit source/sink capabilities, bounded Parquet data-plane payloads, and hash-only receipts. SQLite comes from `rusqlite` with the `bundled` feature (vendored SQLite C source, no system library); the statement cache and the wasm FFI default features stay off.

## Provider manifest

- Provider: `seaglass-local-sqlite`, static native.
- Source endpoint `read_local_sqlite`: requires `SourceRead` and `FilesystemRead`.
- Sink endpoint `write_local_sqlite`: requires `SinkWrite` and `FilesystemWrite`; transactional sink declaration scope `sqlite-table`.
- Data plane: Parquet only. `arrow_ipc` is refused (the Polars IPC writer pulls C compression libraries the workspace keeps out).

## Host authority

The host builds `LocalSqliteIoProvider::new(root, limits, allowed_capabilities)`. Every check below runs before SQLite opens or creates a file:

- capabilities: both the request and the host must grant the endpoint's two capabilities;
- `database_path`: relative, only normal path components, extension `.sqlite`, `.sqlite3`, or `.db`; after symlink resolution the file (or, for a new database, its parent directory) must stay under the canonical root;
- parameters: table and column names must be plain ASCII identifiers not starting with `sqlite_`; exactly one of `table` or `query`;
- source SQL: one statement (no `;`) starting with `SELECT` or `WITH`, and none of the words `ATTACH`, `DETACH`, `PRAGMA` (including `pragma_*` table functions), `load_extension`, `INSERT`, `UPDATE`, `DELETE`, `CREATE`, `DROP`, `ALTER`, `VACUUM`, `REINDEX`, `ANALYZE`, `BEGIN`, `COMMIT`, `ROLLBACK`, `SAVEPOINT`, `RELEASE`;
- sink payload: within the ABI byte limit, carrying schema and data hashes, with bytes that match the declared BLAKE3 data hash; the Parquet payload is decoded and its rows counted and type-checked before the database is opened.

Two more layers run after open: source connections open with `SQLITE_OPEN_READ_ONLY` and every connection sets `SQLITE_LIMIT_ATTACHED` to 0, and a prepared source statement must report `sqlite3_stmt_readonly` (this refuses `WITH ... REPLACE INTO`, which the word list allows because `replace()` is a string function).

## Source

Parameters: `database_path`, `format = "parquet"`, and either `table` (plus optional `columns`, an array of column names) or `query`. Optional `text_columns` (array) names result columns to read as text.

- A table read selects the declared columns (or the projection, in request order) and orders by `rowid` (`_rowid_` or `oid` when a column shadows it) or, for `WITHOUT ROWID` tables, by the primary key, so rows come back in table order even when SQLite would scan a covering index. A query read keeps the query's order.
- Unknown tables, unknown projection columns, virtual tables, repeated result column names, and `text_columns` entries that name no result column fail.
- Rows stream into a budget: more rows than `max_rows`, or more decoded bytes than `max_payload_bytes` (8 bytes per NULL/number, the length of each text/blob), fails with no payload. The encoded Parquet payload is checked against the same limits.

### Type mapping

Each result column maps by the affinity of its declared type (SQLite's rules: `INT` → INTEGER; `CHAR`/`CLOB`/`TEXT` → TEXT; `BLOB` → BLOB; `REAL`/`FLOA`/`DOUB` → REAL; anything else → NUMERIC):

| Affinity | Polars type | Accepted storage classes |
| --- | --- | --- |
| INTEGER | Int64 | INTEGER |
| REAL | Float64 | REAL, INTEGER within ±2^53 |
| TEXT | String | TEXT (valid UTF-8) |
| BLOB | Binary | BLOB |
| NUMERIC | Int64 when every value is an integer, else Float64 | INTEGER, REAL |
| none (expressions, untyped columns) | the first non-null value's class (INTEGER/REAL together give Float64; all NULL gives String) | that class |

SQLite lets any value sit in any column. A value whose storage class the mapping does not accept fails the read with the table (or "query result"), column, and 1-based row, for example `SQLite table counts column total row 2 holds a TEXT value, but the INTEGER column maps to Int64; list the column in text_columns to read it as text`. No partial payload is returned. Columns listed in `text_columns` map to String: integers and reals are rendered as text, and blobs must be valid UTF-8. `DATE`/`DATETIME`/`BOOLEAN` declarations have NUMERIC affinity, so ISO date text in them needs `text_columns`.

## Sink

Parameters: `database_path`, `table`, `format = "parquet"`, `write_mode`.

| Write mode | Behavior |
| --- | --- |
| `create_new` | Fails if the table exists; otherwise creates it (and the database file if missing). |
| `replace` | Drops the existing table, if any, and creates it from the payload schema. |
| `append` | Requires an existing database and table with the same columns in the same order (names compared case-insensitively) whose affinities store the payload types unchanged. |

The whole write runs in one `BEGIN IMMEDIATE` transaction: a failing row (for example a `CHECK` or `NOT NULL` violation) rolls back every statement of the write, and the error names the 1-based row. If the write created the database file and then failed, the file is removed.

Payload column types map to `INTEGER` (Int8–Int64, UInt8–UInt32, UInt64 within the signed 64-bit range, Boolean as 0/1), `REAL` (Float32/Float64; NaN is refused because SQLite would store NULL), `TEXT` (String), and `BLOB` (Binary). Any other type is refused with a request to cast it first.

## Receipts

Receipts carry the shared execution-receipt fields (params hash, schema and data hashes, capabilities used) and an endpoint reference:

```text
seaglass-local-sqlite/read_local_sqlite;db_hash=<16 hex>;identity_hash=<16 hex>;schema_hash=<hash>;rows=<n>;bytes=<n>;write_mode=read
```

`db_hash` hashes the relative database path and `identity_hash` the table name or query text; no raw path, table name, SQL, or row data appears. The source schema hash is computed from the mapped output schema. Sink receipts record the write mode and a `sqlite-tx:<hash>` transaction reference.

## Verification

```bash
cargo nextest run -p seaglass-connector-sqlite
cargo nextest run -p seaglass-pipeline --test provider_boundary -E 'test(sqlite)'
scripts/check-production-connector-catalog-fixture.sh
scripts/check-connector-readiness-matrix.sh
```

Tests create their SQLite databases at test time; no database files are committed.
