# Release connector support scope

This release-facing scope summarizes current connector support after the reviewed S3, HTTP/webhook, and Postgres support-label transitions. It is rendered from `docs/release-readiness-boundary-docs.ncl`.

Status: **bounded connector support only**. This is **not public production readiness**, not an SLA claim, and not a customer-release promotion. The `public-production` profile remains `unsupported-fail-closed` until every public-production evidence family is complete for the same target revision and a separate reviewed promotion change updates that profile. Connector state is split into three separate states: checker evidence eligibility, reviewed connector support-label transition, and public-production readiness.

## Supported connector slices

| Connector | Supported slice | Evidence boundary | Default live access |
| --- | --- | --- | --- |
| S3-compatible object store | Host-approved S3-compatible source/sink operations with bounded endpoint, region, bucket, prefix/key, payload, format, listing/bookmark, write-mode, idempotency, timeout/retry, and redacted receipt policy. | Checker-accepted `s3-production-promotion-evidence/v1` consumed by `promote-s3-object-store-to-production`. | Off by default; `SEAGLASS_S3_LIVE_SMOKE=1` is operator-owned smoke evidence only. |
| HTTP/webhook | Host-approved request-template source/sink operations with bounded endpoint id, method, content-type, response contract, pagination/domain scope, payload/status, idempotency, timeout/retry, and redacted receipt policy. | Checker-accepted `http-webhook-production-promotion-evidence/v1` consumed by `promote-http-webhook-to-production`. | Off by default; `SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1` is operator-owned smoke evidence only. |
| Postgres database | Host-approved Postgres source/sink operations with bounded endpoint/database/schema/table/query-hash, cursor/bookmark policy, row-codec write policy, transaction/SLA envelope, timeout/retry/idempotency, and redacted receipt policy. | Checker-accepted `postgres-database-production-promotion-evidence/v1` consumed by `promote-postgres-database-to-production`. | Off by default; `SEAGLASS_POSTGRES_LIVE_SMOKE=1` and `SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1` are operator-owned smoke evidence only. |

## Public-production non-substitution rule

Bounded connector support evidence does not satisfy public-production evidence families by itself. It does not replace:

- support/SLA policy evidence for a public-production release;
- deployment topology, domains, TLS/cert renewal, and environment-separation evidence;
- trust-boundary and identity/authorization evidence;
- security/privacy review evidence;
- production observability, alerting, incident ownership, backup/restore/DR, rollback/upgrade/migration, capacity/load, release criteria, or customer-support handoff evidence;

Dogfood readiness, optional-expensive gates, connector support bundles, default-off live-smoke receipts, connector production-promotion receipts, and assembler outputs remain separate from the public-production gate. They may be supporting inputs to a future review, but public-production remains `unsupported-fail-closed` until the dedicated public-production profile changes through a separate reviewed promotion. `eligible_for_promotion=true` may come from connector-specific checker acceptance, `production_supported=true` may come only from a reviewed connector support-label transition, and `public-production` readiness remains false unless the separate public-production gate passes.

## Operator summary handoff

`scripts/check-connector-readiness-summary.sh --summary` is the release-facing operator summary for connector-local support. It separates checker evidence eligibility, reviewed connector support labels, default-off live-smoke status, and public-production fail-closed status. Its JSON includes hash-only receipt fields and next actions for accepted, denied, missing-capability, unsupported, and default-off states. Those fields are diagnostic/operator handoff only; they do not expand supported connector breadth and do not substitute for public-production evidence.

## Unsupported adjacent capabilities

Current connector support does not include these adjacent capabilities:

- S3: unrestricted bucket listing, root scans, arbitrary prefixes or object keys, bucket administration, IAM/KMS operations, lifecycle/eventing/replication behavior, object payload capture beyond bounded data-plane reads, or data-lake/table-format integration.
- HTTP/webhook: arbitrary URLs, broad internet egress, server administration, browser/CORS/OAuth flows, public inbound webhook server behavior, streaming, scraping, crawling, polling, unsupported pagination/domain claims, or exactly-once delivery guarantees.
- Postgres: raw credential or DSN parameters, arbitrary SQL, multi-statement SQL, DDL, DCL, admin commands, stored procedures, triggers, extension loading, LISTEN/NOTIFY, CDC/logical replication, broad catalog scans, arbitrary merge SQL, or broad writes outside the accepted transaction/SLA envelope.

## Verification rails

Use these checks for release-boundary review:

```bash
scripts/check-release-readiness-boundary-docs.sh
scripts/check-connector-readiness.sh
scripts/check-dogfood-public-production-boundary.sh
scripts/check-public-production-readiness-views.sh
cargo test -p seaglass-script-tools release_readiness_boundary_docs --lib
cargo test -p seaglass-script-tools dogfood_public_production_boundary --lib
cairn validate --root .
```

The checks above validate the supported connector slices and the public-production fail-closed boundary without live connector credentials, live network access, raw endpoints, raw object keys, raw SQL, request or response bodies, headers, cookies, DSNs, token material, customer identifiers, or private operational material.
