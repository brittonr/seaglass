# MySQL/MariaDB connector

`seaglass-connector-mysql` is a host-approved network connector for one MySQL or MariaDB
database. It mirrors the Postgres connector's authority shape: endpoint, database, table or
query hash, TLS mode, and `credential_ref`, all checked before the client seam opens a
connection. The catalog entry `mysql-database` is `experimental`: every read and write below
is covered by focused tests, but no production support claim is made.

## Authority

A source or sink request is refused before any network I/O unless the host policy allows all
of:

| Request field | Policy field |
| --- | --- |
| `endpoint_url` (`mysql://host:port`) | `allowed_endpoints` |
| `database` | `allowed_databases` |
| `table` | `allowed_tables` |
| `query` (by hash) | `allowed_query_hashes` |
| `credential_ref` | `allowed_credential_refs` |
| `tls_mode` (`require` or `disabled`) | `allowed_tls_modes` |
| `write_mode` (`create_new`, `replace`, `append`) | `allowed_write_modes` |

Capabilities are checked separately: sources need `SourceRead`, `Network`, and `CredentialRef`;
sinks also need `SinkWrite` and `TransactionalWrite`. Raw `user`, `password`, `dsn`, or
`connection_string` parameters are refused, and every diagnostic and receipt carries hashes
instead of the endpoint, database, table, query text, or credential reference.

`SEAGLASS_MYSQL_...` environment names never appear in receipts; the host resolves
`credential_ref` to credentials at adapter construction only.

## Reads

A source reads one table, a column projection of one table, or one approved `SELECT` (approved
by hash) into a bounded Parquet payload. Row and decoded-byte budgets are enforced before the
payload is mapped, and a repeated result column name is refused.

Column types come from column metadata only; a value never widens its column.

| MySQL type | Polars type |
| --- | --- |
| `TINYINT`…`BIGINT`, `YEAR` | `Int64` (`UInt64` for unsigned `BIGINT`) |
| integer listed in `boolean_columns` | `Boolean` |
| `FLOAT`, `DOUBLE` | `Float64` |
| `DECIMAL` | string, never a lossy float |
| `CHAR`, `VARCHAR`, `TEXT`, `ENUM`, `SET`, `JSON` | string |
| binary character set (63) | binary |
| `DATE` | date |
| `DATETIME` | datetime |
| `TIMESTAMP` | datetime, read with the session time zone pinned to UTC |
| `TIME` | unsupported (no exact mapping) |
| `BIT` | unsupported (no exact mapping); cast it in an approved query |

Zero and partial dates (`0000-00-00`, `2024-00-10`) fail the read naming the column and row,
because silently turning them into NULL would publish wrong data. Set `zero_dates = "null"`
on the request to map them to NULL instead. The Rust adapter also pins
`NO_ZERO_DATE,NO_ZERO_IN_DATE,STRICT_ALL_TABLES` on the session.

## Writes

Every write is planned by the provider and executed by the client seam inside one transaction:

- `append` inserts into the existing table; the payload's columns must match the table's.
- `create_new` refuses an existing table and publishes a staged table with `RENAME TABLE`.
- `replace` fills a staging table, swaps it with `RENAME TABLE`, and drops the retired table.

MySQL commits DDL implicitly, so `create_new` and `replace` never `DROP` a live table before
the staged rows are safely written. Sinks refuse a destination whose storage engine is not
transactional (for example `MyISAM`).

## Rust network adapter

`MysqlRustNetworkAdapter` (`mysql` crate, `native-tls`) is the host-owned client. It validates
its connection options without network I/O, refuses a request whose target differs from its
authority, starts read-only read transactions with `sql_select_limit` one row above the budget,
and redacts driver failures.

## Verification

Focused tests cover the type mapping, zero-date handling, budgets, every authority denial
before client effects, the three write modes, non-transactional engines, and commit-count
mismatches. A default-off live smoke runs a real read and a `create_new` write against a
MySQL/MariaDB server:

```bash
SEAGLASS_MYSQL_RUST_ADAPTER_LIVE_SMOKE=1 \
SEAGLASS_MYSQL_ENDPOINT=mysql://127.0.0.1:3306 \
SEAGLASS_MYSQL_DATABASE=analytics \
SEAGLASS_MYSQL_USER=... SEAGLASS_MYSQL_PASSWORD=... \
SEAGLASS_MYSQL_TABLE=people \
SEAGLASS_MYSQL_CREDENTIAL_REF=cred://mysql/analytics \
SEAGLASS_MYSQL_TLS_MODE=require \
cargo nextest run -p seaglass-connector-mysql --run-ignored only -E 'test(live)'
```

Without the opt-in variables the live tests report missing opt-in instead of passing.
