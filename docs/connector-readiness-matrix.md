# Connector readiness matrix

This matrix is generated from the repo-owned connector catalog planning fixture:

- `docs/fixtures/connector-catalog/planned-catalog.ncl`
- `scripts/check-production-connector-catalog-fixture.sh`
- `scripts/check-connector-promotion-boundary.sh` for the connector promotion evidence boundary
- `scripts/check-connector-readiness-summary.sh --json` for machine-readable operator evidence
- `docs/connector-support-artifacts.md`, `docs/fixtures/connector-support-artifacts.json`, and `scripts/check-connector-support-artifacts.sh` for redacted support bundle evidence

It is an operator/product readiness view. Credentialed or networked connectors are supported only when a connector-specific OpenSpec satisfies the production connector promotion gate with complete evidence artifacts, explicit release policy, and checker-backed readiness output, then a reviewed support-label transition updates the catalog/readiness/docs surfaces. S3, HTTP/webhook, and Postgres are production-supported only for the bounded targets and authorities named by their support-label transitions. Connector state is intentionally three-way: `promotion.eligible_for_promotion` records checker-accepted evidence, `production_supported` records the reviewed connector support-label transition, and `state_boundaries.public_production_ready=false` keeps public-production/SLA/customer-release readiness on the separate `public-production` profile.

## Status summary

<!-- BEGIN GENERATED: connector-readiness-status-summary -->
| Connector | Family | Support status | Adapter status | Authority required | Default live network? | Evidence state | Unsupported boundaries |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Local DuckDB | local-database-shaped-fixture | local-only | static-native | `SourceRead`, `SinkWrite`, `FilesystemRead`, `FilesystemWrite` | No | `connector-support-bundle/v1` support bundle unavailable; credential-handling: unsupported boundary: no credential references; incremental-read-semantics: unsupported boundary: no incremental read claim; negative-fail-closed: local provider denial tests cover denied capabilities, path escapes, unsupported SQL, unsupported format, and oversized payloads; network-policy: unsupported boundary: no network access, HTTPFS/S3, MotherDuck, remote DuckDB, or DuckDB-Wasm host filesystem authority; observability: focused provider-boundary test receipts only; docs/duckdb-runtime-split.md blocks local evidence reuse for browser-WASM or MotherDuck support; receipt-redaction: hashed local database/table/query identity and bounded counts; no raw unrestricted host authority; retry-timeout-idempotency: unsupported boundary: no production retry/idempotency claim; schema-discovery: bounded source/sink request and receipt shape only; no production schema-discovery API claim; write-transaction-semantics: append/overwrite local table behavior only; no production transaction claim | production connector catalog breadth; credential references; network access; DuckDB extensions such as HTTPFS; S3, MotherDuck, remote DuckDB, and external catalogs; browser DuckDB-Wasm; MotherDuck/remote DuckDB support via local evidence reuse |
| S3-compatible object store | object-store | supported | trusted-native-object-store-adapter | `SourceRead`, `SinkWrite`, `Network`, `CredentialRef` | No; optional default-off `SEAGLASS_S3_LIVE_SMOKE=1` harness only | `connector-support-bundle/v1` support bundle available; credential-handling: credential_ref only; raw key material, token material, session tokens, and connection strings are unsupported; incremental-read-semantics: bounded prefix inventory/listing and full_scan/object_window/bookmark_resume incremental object reads are supported only inside the accepted prefix/namespace envelope with host-owned bookmark hashes; no unrestricted bucket listing or data-lake catalog claim; negative-fail-closed: denied egress, credentials, prefix escapes, broad scans, unsupported delimiter/page params, oversized inventory results, stale or foreign bookmarks, unsupported read modes, oversized incremental object reads, unsupported formats, oversized payloads, raw-secret params, capability escalation, and missing live-smoke opt-in are covered by focused tests; network-policy: host-approved S3-compatible endpoint, bucket, and prefix allow-lists required before client calls; observability: focused provider and pipeline-boundary test receipts, accepted promotion evidence receipts, plus a default-off host-gated live smoke harness with redacted receipt output; receipt-redaction: receipt stores endpoint/bucket/key/prefix/continuation/bookmark/policy-version/credential/idempotency hashes, never raw credential values; retry-timeout-idempotency: object-store adapter plus in-memory test constructor; explicit idempotency key hash recorded for sinks when provided inside the accepted S3 timeout/retry/idempotency policy; schema-discovery: bounded Parquet/Arrow object payload shape plus host-approved prefix inventory/listing metadata, incremental object-read payload bounds, and accepted S3 promotion evidence; no broad data-lake schema API claim; write-transaction-semantics: create_new/overwrite object writes are supported only inside the accepted bucket/prefix/key, payload, write-mode, and idempotency policy; no relational transaction claim | production support outside the accepted bounded S3 target; live cloud credentialed smoke by default; unrestricted bucket listing, root scans, or arbitrary key access; raw credential parameters; data lake catalog integration, bucket administration, IAM/KMS operations, eventing, lifecycle, or replication; relational transactions or exactly-once object-store delivery guarantees |
| HTTP/webhook | http-api | supported | trusted-native-client-seam | `SourceRead`, `SinkWrite`, `Network`, `CredentialRef` | No; optional default-off `SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1` harness only | `connector-support-bundle/v1` support bundle available; credential-handling: credential_ref only when auth is required; raw API credentials, token material, cookies, headers, URLs, request bodies, DSNs, and connection strings are unsupported; incremental-read-semantics: bounded HTTP pagination supports host-approved none/page_token/cursor modes and opaque page-handle hashes for response-template reads only inside the accepted response-contract scope; no streaming, crawling, polling, or arbitrary production incremental HTTP claim; negative-fail-closed: denied egress, raw URLs, raw headers, raw bodies, raw page tokens, raw-secret params, unauthorized templates/endpoints/methods/content types/response shapes/envelopes/response contracts/pagination modes/page handles, missing network or credential capability, unsupported status codes, malformed response envelopes, schema drift, contract drift, row-limit violations, shaped-byte violations, missing sink idempotency, oversized responses, oversized payloads, and missing live-smoke opt-in are covered by focused tests; network-policy: host-approved request template, endpoint identity, method, content type, timeout, retry policy, and credential reference are required before client calls; observability: focused deterministic provider and pipeline-boundary test receipts, accepted promotion evidence receipts, plus a default-off host-gated live smoke harness with redacted receipt output; receipt-redaction: receipt stores template/endpoint/method/content-type/retry/credential/idempotency/response-shape/envelope/response-contract/pagination/page-handle/response/delivery hashes, never raw URLs, headers, bodies, page tokens, response content, or credential values; retry-timeout-idempotency: bounded timeout/retry/idempotency policy remains host-owned; webhook sink idempotency key is required and recorded only as hashable receipt material inside the accepted support envelope; schema-discovery: bounded JSON/NDJSON/CSV response-shape validation with checked response-contract catalog metadata for template id, endpoint id, response-shape id, envelope, schema-hash, row-count, shaped-byte, pagination mode, drift evidence, and accepted HTTP/webhook promotion evidence; no arbitrary SaaS schema-discovery API claim; write-transaction-semantics: bounded POST webhook/API delivery only inside the accepted method/payload/status/idempotency policy; no transactional, exactly-once, SaaS-specific, or public inbound webhook guarantee | production support outside the accepted bounded HTTP/webhook target; default live network smoke; arbitrary URL access or broad internet egress; raw credential, header, cookie, URL, or body parameters; OAuth/browser consent flows, SaaS-specific adapters, scraping, crawling, streaming, polling, and webhooks as public inbound servers; transactional or exactly-once delivery guarantees |
| Postgres database | relational-database | supported | trusted-native-rust-network-adapter | `SourceRead`, `SinkWrite`, `Network`, `CredentialRef`, `TransactionalWrite` | No; optional default-off `SEAGLASS_POSTGRES_LIVE_SMOKE=1 or SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1` harness only | `connector-support-bundle/v1` support bundle available; credential-handling: credential_ref only; raw database credentials, passwords, tokens, DSNs, and connection strings are unsupported; incremental-read-semantics: full_snapshot, bounded cursor_window pagination, and bookmark_resume semantics are supported only inside the accepted Postgres target, cursor policy, and hash-only cursor/bookmark receipt scope; no CDC, logical replication, or broad production pagination claim; negative-fail-closed: denied egress, credential refs, schemas/tables/query hashes, broad catalog scans, mutation SQL, denied cursor columns, unsupported ordering, oversized cursor page size, stale or foreign bookmarks, CDC/logical-replication-shaped requests, transaction authority, conflict policy, schema drift, nullability mismatch, unsupported row-codec types, oversized discovery responses, oversized payloads, raw-secret params, missing live-smoke opt-in, raw adapter endpoint authority, and mismatched adapter target are covered by focused tests; network-policy: host-approved endpoint, database, schema, table/query hash, TLS mode, credential reference, and host-resolved Rust adapter authority are required before client calls; observability: focused provider and pipeline-boundary test receipts, bounded cursor-pagination receipt tests, Rust adapter construction/source-policy tests, row-codec sink tests, accepted promotion evidence receipts, plus default-off host-gated psql and Rust-adapter smoke harnesses with redacted receipt output; receipt-redaction: receipt stores endpoint/database/schema/table/query/cursor/bookmark/policy-version/credential/idempotency/transaction/payload/schema hashes, never raw credential values, DSNs, SQL, table data values, cursor values, or bookmark material; retry-timeout-idempotency: bounded timeout/retry/idempotency policy is host-owned and bound to the accepted Postgres transaction/SLA envelope; sink idempotency key remains hash-only receipt material; schema-discovery: bounded table schema discovery and schema-hash receipts through deterministic client-seam and Rust network-adapter construction tests plus accepted Postgres promotion evidence; no broad catalog API claim; write-transaction-semantics: row-codec append/overwrite/upsert sink materialization is supported only under explicit conflict target/key/update columns, single-transaction policy, payload limits, and the accepted transaction/SLA envelope; no broad merge claim | production support outside the accepted bounded Postgres target; live database smoke by default; raw credential or DSN parameters; arbitrary SQL, multi-statement SQL, DDL, DCL, admin commands, stored procedures, LISTEN/NOTIFY, and extension loading; CDC, logical replication, broad production pagination, broad catalog scans, or unrestricted incremental-read support; broad database catalog support outside one host-approved Postgres family; transaction support outside the accepted SLA envelope, arbitrary merge SQL, or broad database writes |
<!-- END GENERATED: connector-readiness-status-summary -->

Compatibility markers preserved for legacy checks: bounded prefix inventory/listing tests; bounded HTTP pagination; full_snapshot; cursor_window; bookmark_resume.

## Local file sink contract boundary

The Local file connector is a local-only static-native fixture. It is not production supported. The shell must grant a filesystem root and a host-approved relative output path before each write. Supported formats are CSV, Parquet, and Arrow. Supported write modes are create and overwrite.

The contract records schema-discovery, credential-handling, network-policy, retry-timeout-idempotency, incremental-read-semantics, write-transaction-semantics, receipt-redaction, observability, and negative-fail-closed evidence. Receipts contain only path, schema, data, and optional idempotency hashes. Production connector catalog breadth, network access, and credential references remain unsupported boundaries.

## Promotion gate

The catalog fixture carries machine-readable `promotion_gate` fields for every connector. The readiness summary JSON separates evidence eligibility, connector support labels, and public-production readiness. It derives connector readiness from connector-specific production-promotion evidence checkers and support-label transitions instead of trusting catalog booleans alone:

- `promotion.eligible_for_promotion=true` means the connector-specific promotion checker accepted complete evidence; `false` means blockers remain before a support-label transition can consume evidence.
- `production_supported=true` means a reviewed connector-local support-label transition consumed connector-specific checker-accepted evidence; `production_supported=false` means the connector is not supported for production use.
- `state_boundaries.public_production_ready=false` and `state_boundaries.public_production_status=unsupported-fail-closed` mean bounded connector support still does not satisfy public-production/SLA/customer-release readiness.
- `promotion.required_openspec` names the one-connector promotion change, such as `promote-s3-object-store-to-production`, `promote-http-webhook-to-production`, or `promote-postgres-database-to-production`.
- `promotion.blockers` and `promotion.evidence_artifacts` explain why a connector is blocked without promoting by prose.
- For `s3-object-store`, `promotion.s3_promotion_gate` records the checker status, source fixture `docs/fixtures/s3-production-promotion-evidence.json`, and accepted evidence class. S3 production promotion evidence gate passes when that checker accepts the target evidence. S3, HTTP/webhook, and Postgres derive `eligible_for_promotion=true` only from checker-accepted promotion evidence; current support bundles, response-contract fixtures, local/default-off live-smoke receipts, schema/cursor/bookmark seams, row-codec sink materialization, and assembler outputs are not production support signals by themselves.
- `production_evidence_assembler` entries describe the shared assembly rail from approved redacted/hash-only artifact receipts into connector-specific promotion evidence. The assembler uses an explicit connector adapter, requires target revision/environment, release policy, owner, freshness metadata, source artifact references, and complete evidence-family provenance, and rejects missing families, stale targets, synthetic-as-live inputs, unknown connectors, and raw authority material before writing output. Assembler success is not a production signal; readiness may only use the downstream connector-specific promotion checker result.

Current promotion state:

<!-- BEGIN GENERATED: connector-readiness-promotion-state -->
| Connector | Production supported? | Eligible for promotion? | Required OpenSpec / boundary |
| --- | --- | --- | --- |
| Local DuckDB | No | No | Local DuckDB is a local-only static-native fixture, not a credentialed/networked production connector target. |
| S3-compatible object store | Yes | Yes | `promote-s3-object-store-to-production`; S3 production support transition consumed checker-accepted s3-production-promotion-evidence/v1 for the bounded target; unrestricted bucket listing, arbitrary keys, data lake catalog, and default live cloud access remain unsupported. |
| HTTP/webhook | Yes | Yes | `promote-http-webhook-to-production`; HTTP/webhook production support transition consumed checker-accepted http-webhook-production-promotion-evidence/v1 for the bounded target; arbitrary URLs, broad internet egress, streaming, scraping/crawling, public inbound webhook behavior, and exactly-once delivery remain unsupported. |
| Postgres database | Yes | Yes | `promote-postgres-database-to-production`; Postgres production support transition consumed checker-accepted postgres-database-production-promotion-evidence/v1 for the bounded target; arbitrary SQL, broad catalog scans, and CDC/logical replication remain unsupported. |
<!-- END GENERATED: connector-readiness-promotion-state -->

## Evidence families required before supported status

<!-- BEGIN GENERATED: connector-readiness-evidence-live-gates -->
Every connector entry must account for these evidence families before any production-support claim:

1. schema-discovery
2. credential-handling
3. network-policy
4. retry-timeout-idempotency
5. incremental-read-semantics
6. write-transaction-semantics
7. receipt-redaction
8. observability
9. negative-fail-closed

Support artifact availability is reported separately from production support. S3, HTTP/webhook, and Postgres support artifacts are supporting evidence for their bounded supported slices, but support bundles alone still do not create a production claim.

Default-off live network gates:

| Connector | Default live network gate |
| --- | --- |
| Local DuckDB | No |
| S3-compatible object store | No; optional default-off `SEAGLASS_S3_LIVE_SMOKE=1` harness only |
| HTTP/webhook | No; optional default-off `SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1` harness only |
| Postgres database | No; optional default-off `SEAGLASS_POSTGRES_LIVE_SMOKE=1 or SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1` harness only |
<!-- END GENERATED: connector-readiness-evidence-live-gates -->

Benchmark connector profiles stay independently default-off:

- `SEAGLASS_S3_NYC_TLC_LIVE=1` reads one capped byte range under the reviewed
  public `trip data/` key class and emits only redacted row-count evidence.
- `SEAGLASS_POSTGRES_TPCH_LIVE=1` creates four bounded TPC-H-shaped tables,
  verifies their row counts through the existing Postgres shell boundary, and
  drops its schema before completion.

## Production evidence assembler boundary

The assembler rail is an operator convenience and validation boundary, not a readiness shortcut. Its inputs must already be redacted/hash-only artifact references or receipts; it must not read credentials, call live connector clients, run SQL, fetch URLs, list object stores, or resolve credential references. Its output must be one of the existing connector-specific promotion schemas and must remain subject to that connector's checker before any readiness state changes. Checked-in assembler fixtures are redacted regression evidence. They can prove promotion eligibility only after the connector-specific checker accepts them; they never flip production support by themselves.

Assembler output is accepted by readiness only through this sequence:

1. `scripts/assemble-connector-production-evidence.sh --input <redacted-input> --output <assembled-output>` validates the assembler input and writes a connector-specific evidence document.
2. The assembler immediately runs the matching connector promotion validator for S3, HTTP/webhook, or Postgres before reporting success.
3. Readiness summary state may consume only the promotion-checker result; it must not infer support from assembler success, support bundle presence, checked-in synthetic outputs, or catalog booleans.
4. Checked-in fixture outputs under `docs/fixtures/connector-production-evidence-assembler/outputs/` remain regression evidence with `production_supported=false`; checker-accepted outputs may carry `eligible_for_promotion=true` and `non_promoting=false`.

## Current high-value gaps

<!-- BEGIN GENERATED: connector-readiness-unsupported-boundaries -->
1. **Public-production release profile:** connector-specific support is active only for bounded connector-local targets where `production_supported=true`; public-production remains unsupported-fail-closed until every public-production evidence family is ready and separately approved.
2. **Local DuckDB unsupported boundaries:** production connector catalog breadth; credential references; network access; DuckDB extensions such as HTTPFS; S3, MotherDuck, remote DuckDB, and external catalogs; browser DuckDB-Wasm; MotherDuck/remote DuckDB support via local evidence reuse. Public-production status: `unsupported-fail-closed`.
2. **S3-compatible object store unsupported boundaries:** production support outside the accepted bounded S3 target; live cloud credentialed smoke by default; unrestricted bucket listing, root scans, or arbitrary key access; raw credential parameters; data lake catalog integration, bucket administration, IAM/KMS operations, eventing, lifecycle, or replication; relational transactions or exactly-once object-store delivery guarantees. Public-production status: `unsupported-fail-closed`.
2. **HTTP/webhook unsupported boundaries:** production support outside the accepted bounded HTTP/webhook target; default live network smoke; arbitrary URL access or broad internet egress; raw credential, header, cookie, URL, or body parameters; OAuth/browser consent flows, SaaS-specific adapters, scraping, crawling, streaming, polling, and webhooks as public inbound servers; transactional or exactly-once delivery guarantees. Public-production status: `unsupported-fail-closed`.
2. **Postgres database unsupported boundaries:** production support outside the accepted bounded Postgres target; live database smoke by default; raw credential or DSN parameters; arbitrary SQL, multi-statement SQL, DDL, DCL, admin commands, stored procedures, LISTEN/NOTIFY, and extension loading; CDC, logical replication, broad production pagination, broad catalog scans, or unrestricted incremental-read support; broad database catalog support outside one host-approved Postgres family; transaction support outside the accepted SLA envelope, arbitrary merge SQL, or broad database writes. Public-production status: `unsupported-fail-closed`.
3. **Incremental-read summaries:**
   - **Local DuckDB:** unsupported boundary: no incremental read claim
   - **S3-compatible object store:** bounded prefix inventory/listing and full_scan/object_window/bookmark_resume incremental object reads are supported only inside the accepted prefix/namespace envelope with host-owned bookmark hashes; no unrestricted bucket listing or data-lake catalog claim
   - **HTTP/webhook:** bounded HTTP pagination supports host-approved none/page_token/cursor modes and opaque page-handle hashes for response-template reads only inside the accepted response-contract scope; no streaming, crawling, polling, or arbitrary production incremental HTTP claim
   - **Postgres database:** full_snapshot, bounded cursor_window pagination, and bookmark_resume semantics are supported only inside the accepted Postgres target, cursor policy, and hash-only cursor/bookmark receipt scope; no CDC, logical replication, or broad production pagination claim
4. **DuckDB breadth:** local DuckDB is static-native/local-only; browser/Node DuckDB-Wasm and MotherDuck/remote DuckDB are separate planned runtime profiles with distinct authority/evidence requirements; no browser DuckDB-Wasm, MotherDuck, HTTPFS/S3, remote DuckDB, or extension-backed support exists yet.
<!-- END GENERATED: connector-readiness-unsupported-boundaries -->

## Human summary UX

`check-connector-readiness-summary.sh --summary` prints one compact status line per connector plus an `operator_guidance:` line. The status line carries support status, authority, default-off live gates, evidence count, promotion blockers, and `next_action=` guidance. The operator guidance line names next actions for accepted, denied, missing-capability, unsupported, and default-off live-smoke states, plus the accepted schema-discovery shape. This is terminal UX only: JSON stays on `connector-readiness-summary/v2` unless a future change explicitly versions it.

Human output must keep `production_supported=false` for local-only or unsupported connectors; S3, HTTP/webhook, and Postgres may report `production_supported=true` only because their support-label transitions consume accepted checker evidence. JSON additionally reports `state_boundaries` so operators can see evidence eligibility, connector-local support, and public-production fail-closed status as separate states. JSON also reports `operator_guidance` with `status_next_actions`, `schema_discovery`, `denial_boundary`, `redacted_receipt_fields`, and `forbidden_raw_material`; those values are redacted labels or hash-field names only.

Example marker shape:

```text
- S3-compatible object store: supported / adapter; ... production_supported=true; eligible_for_promotion=true; ... next_action=maintain bounded S3 support evidence
- HTTP/webhook: supported / adapter; ... production_supported=true; eligible_for_promotion=true; ... next_action=maintain bounded HTTP/webhook support evidence
- Postgres database: supported / adapter; ... production_supported=true; eligible_for_promotion=true; ... next_action=maintain bounded Postgres support evidence
  operator_guidance: accepted=...; denied=...; missing_capability=...; unsupported=...; default_off=...; schema=...
```

Denied, missing-capability, schema-drift, and payload-bound messages must fail before connector clients read or write external state. Default-off live-smoke guidance must identify the opt-in environment shape and hash-only evidence output without embedding credentials, URLs, DSNs, SQL, object keys, headers, bodies, cookies, private endpoints, or token material.

## Verification

The checker can be run locally with:

```bash
scripts/check-connector-readiness.sh

# Focused component checks, useful while debugging the gate:
scripts/check-production-connector-catalog-fixture.sh
scripts/check-connector-support-artifacts.sh
scripts/check-connector-readiness-summary.sh --self-test
scripts/check-connector-readiness-summary.sh --summary
scripts/check-connector-readiness-summary.sh --json > /tmp/seaglass-connector-readiness-summary.json
scripts/check-connector-readiness-summary.sh --validate-json /tmp/seaglass-connector-readiness-summary.json
scripts/check-connector-promotion-boundary.sh
scripts/check-connector-readiness-matrix.sh
scripts/check-release-readiness-boundary-docs.sh
```

`scripts/check-connector-readiness.sh` is the compact local gate for the connector-readiness surface. It runs the production catalog fixture guard, support artifact freshness guard, promotion-boundary guard, summary self-test, and matrix consistency check without using live connector credentials.

The matrix checker exports the Nickel catalog when `nickel` or `nix run nixpkgs#nickel` is available, then verifies that this document preserves the catalog status, adapter, authority, default-off live-smoke boundaries, required evidence families, and production support claims. The summary script uses the same catalog fixture as source of truth and emits deterministic text/JSON without live connector credentials, network access, raw credentials, URLs, headers, bodies, cookies, DSNs, or public-production promotion.
