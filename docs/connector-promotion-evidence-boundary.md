# Connector promotion evidence boundary

This boundary defines the minimum evidence contract before any Seaglass connector can be described as production-supported. Current S3, HTTP/webhook, and Postgres connector support labels are valid only for the bounded targets whose connector-specific promotion checker accepted a complete evidence package and whose separate reviewed promotion change updated catalog/readiness/docs together. Other connector artifacts remain experimental or dogfood-only unless they follow the same path.

Public-production remains unsupported-fail-closed. Connector evidence can be a useful input to future production review, but it does not satisfy public-production readiness families by itself and must not create a public-production SLA, customer-release, or broad support claim.

## Required promotion fields

A connector proposed for production support must provide a redacted/hash-only evidence package with all of these fields:

| Field | Boundary |
| --- | --- |
| `connector_id` | Stable connector id matching the catalog entry. |
| `supported_operations` | Explicit source/sink operations covered by this evidence; no broad implied surface. |
| `data_authority_boundary` | Host/data authority scope, including denied adjacent capabilities. |
| `credential_handling_boundary` | Credential-reference policy and redaction guarantees; no raw credentials. |
| `error_retry_behavior` | Timeout, retry, idempotency, backoff, and fail-closed error classes. |
| `target_revision` | Exact code revision and environment scope. |
| `owner` | Support owner for the connector-specific promotion package. |
| `evidence_artifacts` | Complete artifact references for every required family in the connector catalog. |
| `rollback_disable_plan` | Operator rollback, disable, and emergency-deny path. |
| `captured_at` | Freshness metadata for the target promotion window. |

Missing or partial fields fail closed. Support bundles, default-off smoke receipts, fixture corpora, and assembler outputs are non-promoting inputs until the final connector-specific promotion receipt passes its checker and a support-label transition consumes it.

## Hardening non-promotion boundary

Hardened external connectors remain non-promoting until the matching promotion checker accepts complete connector-specific evidence. Hardening work can improve validation, redaction, default-off smoke behavior, fixtures, retries, observability, and failure modes, but hardening evidence does not change production support labels by itself.

Forbidden wording before promotion acceptance must not claim that hardening equals production support, default-off smoke proves support, or a support bundle has been accepted as the production-support decision.

Support-label transition rules:

1. `production_supported=false` and `eligible_for_promotion=false` while evidence is incomplete, synthetic-only, default-off smoke-only, or blocked.
2. `eligible_for_promotion=true` only after connector-specific promotion checker acceptance exists for the target connector and target revision.
3. `production_supported=true` only after a separate reviewed support-label transition consumes that promotion acceptance and updates the catalog/readiness surface.
4. S3, HTTP/webhook, and Postgres require separate promotion acceptance; one connector's acceptance does not exempt another connector.

## Current boundary

- `production_supported=true` is allowed for S3 only because `promote-s3-object-store-to-production` consumes accepted checker evidence and updates catalog/readiness/docs together for the bounded object-store target.
- `production_supported=true` is allowed for HTTP/webhook only because `promote-http-webhook-to-production` consumes accepted checker evidence and updates catalog/readiness/docs together for the bounded HTTP/webhook target.
- `production_supported=true` is allowed for Postgres only because `promote-postgres-database-to-production` consumes accepted checker evidence and updates catalog/readiness/docs together for the bounded database target.
- `eligible_for_promotion=true` is allowed for S3, HTTP/webhook, and Postgres only because the matching connector-specific checker accepts complete evidence.
- Experimental, local/default-off, dogfood-only, support-bundle-only, capture-receipt-only, and assembler-only evidence must stay separate from production support claims.
- Public-production remains unsupported-fail-closed until every public-production family is ready and a separate reviewed promotion change links connector evidence to that profile.

## Deterministic checker

Run:

```bash
scripts/check-connector-promotion-boundary.sh
```

The checker verifies this document, the connector catalog promotion gates, readiness summary JSON, and public-production separation markers. It rejects missing field markers, premature `production_supported=true` or `eligible_for_promotion=true` outside a reviewed support-label transition, absent evidence artifact families, stale/incorrect promotion gate sources, and public-production overclaims.
