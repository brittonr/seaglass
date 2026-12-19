# Postgres connector (bounded production support)

Status: **production-supported trusted-native Rust adapter for the bounded Postgres source/sink slice** named by checker-accepted `postgres-database-production-promotion-evidence/v1`. This does not enable live database access by default and does not expand authority beyond the accepted target, transaction/SLA envelope, and denied adjacent-capability list.

## Supported slice

The connector exposes one Postgres database family behind the provider source/sink ABI:

- source endpoint: `read_postgres`
- sink endpoint: `write_postgres`
- provider id: `postgres-database`
- required authority: `Network`, `CredentialRef`, and `TransactionalWrite` for sinks

Default tests use a deterministic client seam, not a live database. A host shell must approve network egress and resolve credential references before any real adapter can connect. The optional live smoke harness is default-off and only runs when an operator explicitly sets host-owned Postgres policy environment variables.

## Host-owned policy

Endpoint parameters may contain only host-approved identifiers and policy values:

- endpoint URL identity
- database, schema, and table allow-list entries
- constrained read-only query material that is checked by stable hash
- credential reference
- TLS mode
- bounded Arrow IPC or Parquet payload format
- explicit incremental read mode (`full_snapshot`, `cursor_window`, or `bookmark_resume`) plus approved cursor columns/bookmark references for sources
- write mode, conflict policy, conflict target/key/update-column policy, transaction mode, and optional idempotency key for sinks

Raw passwords, tokens, DSNs, connection strings, and resolved credential values are not accepted in endpoint parameters, fixtures, docs, tests, logs, or receipts. Host-resolved credential material belongs only at the concrete adapter construction boundary.

## Source boundaries

Sources support bounded reads from either an approved table or a constrained read-only SQL query. They also expose deterministic schema discovery for one host-approved table and explicit incremental read shapes: `full_snapshot`, `cursor_window`, and `bookmark_resume` inside the accepted target scope. Cursor windows require an allow-listed cursor column and explicit start/end bounds; bookmark resume requires an allow-listed bookmark-reference hash. The provider rejects broad catalog scans, multi-statement SQL, mutation SQL, DDL/DCL/admin commands, stored procedures, LISTEN/NOTIFY, extension loading, unapproved schemas/tables/query hashes, stale or foreign bookmarks, unsupported formats, oversized discovery responses, and oversized payloads. These semantics do not claim CDC, logical replication, or broad production pagination beyond the accepted cursor policy.

## Sink boundaries

Sinks require explicit write mode, conflict policy, transaction boundary, payload limits, schema hash identity, bounded inline row payloads, and `TransactionalWrite` authority. The row codec materializes only schema-aware scalar rows whose column set/order, supported types, nullability, row count, byte count, schema hash, and data hash are validated before adapter writes. Append, overwrite, and bounded upsert are supported behind explicit policy and the accepted transaction/SLA envelope. Overwrite requires `replace` conflict policy plus `single_transaction`; upsert requires an approved conflict target, approved key columns, approved update columns, and an explicit conflict action (`update_columns` or `nothing`). This does not claim arbitrary merge SQL, CDC, replication, or broad database catalog support.

## Receipts

Receipts record stable hashes for endpoint, database, schema, table/query, discovered schema, cursor identity, bookmark identity, credential reference, idempotency key, input data, and transaction identity. Receipts must not expose raw credential material, DSNs, unrestricted SQL text, raw cursor bounds, raw bookmark references, or unrestricted database authority.

## Production promotion boundary

Postgres production support is active only because the support-label transition consumed checker-accepted `postgres-database-production-promotion-evidence/v1` for connector id `postgres-database`. Support bundles, deterministic provider seams, bounded schema/cursor/bookmark tests, row-codec append/overwrite/upsert sink materialization, default-off `SEAGLASS_POSTGRES_LIVE_SMOKE=1` receipts, and default-off `SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1` receipts remain non-promoting by themselves.

The accepted evidence set is release- and environment-scoped, redacted/hash-only, and includes target revision, release policy, support owner, captured-at/freshness metadata, transaction/SLA envelope, schema-discovery contract, source incrementality contract, sink write/transaction contract, credential-reference policy, network policy, timeout/retry/backoff/idempotency policy, observability artifacts, rollback/runbook artifacts, negative fail-closed receipts, readiness/catalog integration, `production_supported=true`, and `promotion_gate=passed`. The checker rejects missing, stale, unredacted, cross-target, or incomplete evidence without echoing raw authority material.

## Optional default-off live smoke

`scripts/check-postgres-live-smoke.sh` is an operator-owned evidence harness for a real Postgres table read. It is safe in default local checks: without `SEAGLASS_POSTGRES_LIVE_SMOKE=1`, it exits 0 as a skipped check and performs no network I/O.

Live mode requires host-owned policy, not committed credentials:

- `PGHOST`, `PGDATABASE`, `PGUSER`, and `PGSSLMODE=require`
- `SEAGLASS_POSTGRES_CREDENTIAL_REF`
- `SEAGLASS_POSTGRES_ALLOWED_SCHEMA`
- `SEAGLASS_POSTGRES_ALLOWED_TABLE`

If `psql` needs resolved credential material, provide it through host-owned `psql` mechanisms such as process environment or service files. Do not commit, log, or paste raw passwords, tokens, DSNs, or connection strings. The harness emits a redacted JSON receipt containing only status, row-count metadata, TLS mode, and identity hashes. This smoke is operational evidence only and cannot expand the supported target or authority.

## Rust network adapter

Seaglass also includes an experimental host-owned Rust network adapter behind the existing `PostgresClient` seam. The adapter is constructed only from host-resolved authority: endpoint identity, database, credential reference, resolved credential wrapper, `tls_mode = require`, explicit connect/statement timeouts, and row/payload limits. Endpoint params, docs, fixtures, logs, and receipts remain credential-reference-only. Public Nickel, JSON, Preserves text/binary, and `.sg` pipeline codecs reject inline credentials on import or export; `.sg` document materialization enforces the same boundary. This includes sensitive parameter names, raw credential URIs in `_ref` values, provider names, or endpoint identities, and bare values under credential-bearing `_ref` keys; errors omit the secret. Use a non-empty opaque reference such as `dsn_ref = "cred://postgres/source"` for host resolution. Rejected document IO updates leave the existing saved bytes intact.

Endpoint credential detection also covers header-style parameter names such as `X-API-Key` and `access-key`, plus percent-encoded sensitive URL query keys such as `pa%73sword`. Credential-bearing `*_ref` values must be non-empty `cred://...` references without inline authority; unrelated `_ref` metadata may remain ordinary strings.

The direct `pipeline_to_nickel*` and `nickel_to_pipeline*` helpers and the concrete `NickelPipelineCodec` adapter apply the same checks. The web editor's styled Nickel preview therefore reports a redacted error rather than displaying an inline credential. Applying a Nickel edit also uses the guarded importer: an inline credential is rejected without changing the pipeline, while a credential reference remains editable.

Browser migration from the legacy `global_radio_data` key must encode and store a guarded Automerge document before the pipeline is used or the old key is removed. Credential-bearing legacy JSON is not loaded; its key remains for recovery or explicit clearing. Opaque credential references migrate and survive reload. Browser project autosave remains opt-in.

Strict authored Nickel evaluation rejects inline endpoint credentials in both source text and `.ncl` files before returning a pipeline or JSON projection. This covers daemon `PUT /pipeline` and CLI/file imports; rejection omits the credential and leaves an already loaded daemon pipeline unchanged.

The Rust adapter supports bounded table/read-only-query source counts, schema discovery, and prevalidated row-codec append/overwrite/upsert sink writes through the provider seam. Row-codec sink writes remain host-gated and schema-aware; they are supported only inside the accepted Postgres target and do **not** create a complete public database connector.

### Cursor windows

A `cursor_window` read counts the rows whose cursor value lies in the half-open window `[start, end)`. The adapter asks the server to describe the cursor column of the approved table or query (no rows are read) and casts both bounds to that type (`cursor >= $1::text::<type> AND cursor < $2::text::<type>`), so the window follows the column's value order: `9 < 10` for integer and numeric cursors, and instants rather than text renderings for timestamptz. Supported cursor column types are `smallint`, `integer`, `bigint`, `numeric`, `date`, `timestamp`, `timestamptz`, `text`, and `varchar`; any other type is refused with `LocalEndpointDenied` before the window query runs. A bound the type cannot parse fails in the server.

The row window is `page_rows × max_pages`, capped at the host `max_rows`. The adapter reads at most one row past it; when the window holds more rows than that, the read is refused (`narrow the window bounds`) and returns no bookmark, so a later window never starts past rows that were not read. Ties on a non-unique cursor column are safe without a keyset tiebreaker: the window is bounded by value, every row with a value in `[start, end)` is counted or the read is refused, and the next window starts at `end`, so equal values are never split across two windows. The `ordering` parameter is part of the bookmark identity only; the count does not depend on row order.

The adapter applies the host statement timeout as a connection startup option (`-c statement_timeout=<ms>`).

### Sink loading

Append and overwrite (truncate-then-append) writes have no conflict clause and load rows with `COPY ... FROM STDIN (FORMAT binary)` through the `postgres` crate's `BinaryCopyInWriter`, inside the same single transaction as the optional `TRUNCATE`. Each value is sent in its own binary type: `Int64` as `bigint`, `Float64` as `double precision` (including NaN, ±Infinity, and -0), `Boolean` as `boolean`, and `Utf8` as `text`; `Date`, `DateTime`, and `Time` travel as text and are cast by the server. Inside the transaction the adapter reads the target's column types from `pg_catalog.pg_attribute`:

- When every target column has exactly the bound type, rows are copied straight into the target.
- Otherwise (date/time columns, or target types such as `integer` or `varchar(n)`), rows are copied into a temporary `seaglass_sink_stage` table (`ON COMMIT DROP`) and moved by one `INSERT ... SELECT ... ORDER BY` input position. That statement applies the same casts (`::date`, `::timestamptz`, `::time`) and assignment coercions as the INSERT path, so a value the target cannot hold fails the whole write.

Upserts need `ON CONFLICT` and keep one INSERT per row, through a statement prepared once per batch. Parameters bind in the same binary types (`$n::bigint`, `$n::text::date`, typed nulls). Both paths report the rows the database added as the material row count; the transaction reference and schema hash do not depend on the path, so receipts are identical. The live tests compare table contents (`SELECT t::text ... ORDER BY id`) after append, overwrite, and upsert of the same generated rows on both a direct-copy table and a staged table.

A bounded opt-in benchmark, `postgres_rust_adapter_live_sink_bench_copy_and_insert` (`SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_BENCH=1` plus the live variables below, `--no-capture`), writes 20,000 generated rows per path and prints rows/sec. Measured on 2026-11-09 against a local PostgreSQL 18.6 over TLS on loopback, release profile, three runs on a shared 32-core host under load (load average ~90):

| Table | COPY (append) rows/sec | Prepared INSERT (upsert) rows/sec |
| --- | --- | --- |
| native types (direct COPY) | 191,000–281,000 | 17,900–23,000 |
| integer/varchar/date/timestamptz/time (staged COPY) | 117,000–136,000 | 18,700–22,500 |

### Live scratch tests

The crate's ignored `postgres_rust_adapter_live_*` tests generate their tables and rows at test time; nothing is committed as fixture data. They need `SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1`, `PGHOST`, `PGPORT`, `PGDATABASE`, `PGUSER`, `PGPASSWORD`, and `SEAGLASS_POSTGRES_SCRATCH_SCHEMA`, a schema in which the tests may create and drop `seaglass_live_*` tables. The adapter requires TLS with a certificate the host trusts (for a local server with a self-signed certificate, `SSL_CERT_FILE=<cert>`). The command below leaves out the table-read smoke (which needs `SEAGLASS_POSTGRES_ALLOWED_*`) and the benchmark.

```bash
cargo nextest run -p seaglass-connector-postgres --run-ignored only -E 'test(/live_/) - test(live_smoke) - test(live_sink_bench)'
```

Default local evidence remains no-network:

```bash
scripts/check-postgres-rust-adapter-smoke.sh --self-test
scripts/check-postgres-rust-adapter-smoke.sh
scripts/check-postgres-nix-container-live-smoke.sh --self-test
scripts/check-postgres-nix-container-live-smoke.sh
```

Opted-in live Rust adapter source/schema evidence requires `SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1` plus host-owned `PGHOST`, `PGDATABASE`, `PGUSER`, `PGPASSWORD`, `SEAGLASS_POSTGRES_CREDENTIAL_REF`, `SEAGLASS_POSTGRES_ALLOWED_SCHEMA`, and `SEAGLASS_POSTGRES_ALLOWED_TABLE`. Optional live write evidence is separately gated by `SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_WRITE_SMOKE=1` and must use a host-approved target table plus a bounded row-codec payload; without that opt-in, sink-write evidence is recorded as skipped/default-off. The receipt hashes endpoint/database/user/schema/table/credential-ref identity and must not contain raw authority material.

The checked-in Nix-container rail is also default-off. With `SEAGLASS_POSTGRES_NIX_CONTAINER_LIVE_SMOKE=1` and `SEAGLASS_POSTGRES_NIX_CONTAINER_EVIDENCE_DIR=<dir>`, `scripts/check-postgres-nix-container-live-smoke.sh` builds a local Nix Docker Postgres service, runs both psql and Rust-adapter live smokes against an allow-listed TLS table, and records hash-only evidence. It is local harness evidence only and cannot expand the accepted production support scope or SLA envelope.

## Verification

Focused checks:

```bash
scripts/check-postgres-live-smoke.sh --self-test
scripts/check-postgres-live-smoke.sh
scripts/check-postgres-rust-adapter-smoke.sh --self-test
scripts/check-postgres-rust-adapter-smoke.sh
scripts/check-production-connector-catalog-fixture.sh
RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=/home/brittonr/.cargo-target-io-plugin cargo test -p seaglass-connector-postgres --lib
RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=/home/brittonr/.cargo-target-io-plugin cargo test -p seaglass-pipeline --test provider_boundary postgres
cairn validate --root .
cairn gate tasks promote-postgres-database-to-production --root .
```
