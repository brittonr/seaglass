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

Seaglass also includes an experimental host-owned Rust network adapter behind the existing `PostgresClient` seam. The adapter is constructed only from host-resolved authority: endpoint identity, database, credential reference, resolved credential wrapper, `tls_mode = require`, explicit connect/statement timeouts, and row/payload limits. Endpoint params, docs, fixtures, logs, and receipts remain credential-reference-only.

The Rust adapter supports bounded table/read-only-query source counts, schema discovery, and prevalidated row-codec append/overwrite/upsert sink writes through the provider seam. Row-codec sink writes remain host-gated and schema-aware; they are supported only inside the accepted Postgres target and do **not** create a complete public database connector.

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
