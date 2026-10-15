# S3 production-promotion evidence receipt

This document defines the machine-readable S3 production-promotion receipt used by `docs/fixtures/s3-production-promotion-evidence.json`. The receipt is checker-accepted repo-owned redacted evidence. The fixture itself keeps `production_supported=false` as a compatibility marker and reports `eligible_for_promotion=true` after every required artifact family is complete; the separate `promote-s3-object-store-to-production` support-label transition consumes that accepted evidence before catalog/readiness/docs may report S3 production support.

## Receipt schema

The fixture uses `schema_version` `s3-production-promotion-evidence/v1` and names the S3 connector plus the required OpenSpec change, `promote-s3-object-store-to-production`.

Required top-level fields:

- `schema_version`: stable receipt schema id.
- `connector_id`: `s3-object-store`.
- `required_openspec`: change id that owns the future production promotion.
- `target.revision`: redacted revision identity for the evidence target.
- `target.environment`: redacted environment label for the evidence target.
- `target.owner`: owner for the synthetic receipt bundle.
- `target.captured_at`: UTC timestamp for the fixture capture.
- `state.production_supported`: remains `false` in the evidence receipt itself; the support-label transition consumes this receipt to update catalog/readiness support state.
- `state.eligible_for_promotion`: `true` when every required family passes the checker.
- `state.non_promoting`: `false` for checker-accepted promotion evidence; capture-only receipts remain non-promoting.
- `required_artifacts`: map from required artifact family id to a structured receipt entry.
- `redacted_identities`: map of redacted or hash-only identity references used by entries.
- `forbidden_claims`: scope boundaries that the receipt must not promote.

The legacy top-level `production_supported`, `eligible_for_promotion`, and `non_promoting` booleans are preserved as compatibility markers for `scripts/check-s3-production-promotion-evidence.sh`; they must mirror the structured `state` object.

## Required artifact families

Each entry in `required_artifacts` must contain:

- `family_id`: same id as the map key.
- `status`: current evidence state; checker-accepted families use `complete-synthetic-redacted`.
- `receipt_paths`: redacted fixture paths for evidence receipts in that family.
- `blockers`: family blockers; checker-accepted families use an empty list.
- `owner`: accountable owner for the synthetic fixture entry.
- `captured_at`: UTC timestamp for the entry.
- `redacted_identity_refs`: keys into `redacted_identities`; values must not include raw authority, namespace, credential, object, payload, bookmark, idempotency, schema, or run material.

Required families:

1. schema-discovery
2. credential-handling
3. network-policy
4. retry-timeout-idempotency
5. incremental-read-semantics
6. write-transaction-semantics
7. receipt-redaction
8. observability
9. negative-fail-closed
10. live-evidence
11. release-policy
12. rollback-plan
13. support-owner

## Relationship between support bundles, capture receipts, and checker acceptance

S3 currently has three distinct non-interchangeable evidence surfaces:

1. `connector-support-bundle/v1` entries in `docs/fixtures/connector-support-artifacts.json` are experimental operator/support evidence. They describe bounded provider tests, default-off smoke receipts, retry/error taxonomy, freshness, and hash-only authority references. They are useful promotion inputs, but they are always non-promoting and must keep `production_supported=false`.
2. `s3-production-evidence-capture-receipt/v1` records are default-off capture-harness outputs. They prove a host-approved capture plan produced redacted/hash-only family receipts within explicit policy bounds. They may feed selected `required_artifacts.<family_id>` fields in the production-promotion receipt, but they are capture evidence only and must keep `production_supported=false`, `eligible_for_promotion=false`, and `non_promoting=true`.
3. `s3-production-promotion-evidence/v1` in `docs/fixtures/s3-production-promotion-evidence.json` is the connector-specific production-promotion receipt. It is the only S3 evidence surface the readiness summary may use to derive future production promotion state, and it covers every required artifact family, release policy, rollback context, support owner, target revision, and environment before S3 becomes eligible.

A passing connector support bundle check or a present capture receipt does not imply the S3 production-promotion gate passes. The readiness summary may report S3 as eligible only when the production-promotion receipt is complete, redacted/hash-only, fresh for the target revision/environment, and checker-approved by `scripts/check-s3-production-promotion-evidence.sh`.

Operational rule: support bundles describe current experimental support posture, capture receipts describe bounded acquisition events, and checker acceptance is the only promotion signal. Do not copy support-bundle success or capture-receipt presence into `production_supported=true` or `eligible_for_promotion=true`; only checker-accepted `s3-production-promotion-evidence/v1` can set `eligible_for_promotion=true`, and only a support-label transition can set `production_supported=true`.

## Default-off capture harness policy boundary

Future S3 production evidence capture must remain host-policy-owned and default-off. A live capture plan may only be approved when the operator supplies both `SEAGLASS_S3_PRODUCTION_EVIDENCE_CAPTURE=1` and a host-approved policy with schema `s3-production-evidence-capture-policy/v1`.

The host policy must describe the capture target using redacted/hash-only references, not raw authority material:

- `connector_id`: exactly `s3-object-store`.
- `target`: redacted revision, environment, and owner labels.
- `authority`: credential reference id, endpoint class, and region/partition labels; never raw credentials, credential-bearing URLs, authorization headers, or raw endpoint URLs.
- `namespace_policy`: hash-only bucket and prefix identities, approved prefix scope, and explicit denial of root scans, unrestricted listing, arbitrary prefixes, and object payload capture.
- `capture_bounds`: maximum objects, maximum bytes inspected, timeout/retry bounds, and allowed evidence families.
- `redaction_policy`: hash algorithm, redacted identity labels, and forbidden raw field classes.
- `approvals`: host approval id, approver label, and UTC approval timestamp.

Missing opt-in, missing policy, malformed policy, raw authority/namespace material, unsupported broad scans, and unsupported evidence families must produce a denied plan with `client_effects_allowed=false` before S3 client construction, credential loading, endpoint resolution, request signing, listing, object reads, or receipt writes. Denial diagnostics may identify reason codes and rejected field classes, but must not echo rejected values.

## Capture receipt shape and promotion-evidence mapping

The capture harness writes `s3-production-evidence-capture-receipt/v1` records. These records are commit-safe inputs to the production-promotion receipt; they are not production-promotion receipts by themselves.

Required capture receipt fields:

- `schema_version`: exactly `s3-production-evidence-capture-receipt/v1`.
- `connector_id`: exactly `s3-object-store`.
- `capture_id`: deterministic redacted id for the capture run.
- `target`: redacted revision, environment, owner, and UTC `captured_at` labels.
- `policy`: host policy id, approval id, policy hash, approved prefix-scope label, and capture bounds.
- `families`: map from evidence family id to status, redacted receipt paths, blocker codes, bounded counts, and hash-only identity refs.
- `redacted_identities`: labels to stable hashes or redacted handles for endpoint class, credential reference, bucket identity, prefix identity, object identity set, payload/schema identities, bookmark identity, idempotency identity, and run identity.
- `diagnostics`: safe reason codes, warning codes, and validation summaries with no raw values.
- `state.production_supported`: `false` unless the assembled promotion evidence is separately accepted.
- `state.eligible_for_promotion`: `false` unless the assembled promotion evidence is separately accepted.
- `state.non_promoting`: `true` for capture-only receipts.

Mapping into `s3-production-promotion-evidence/v1` is family-scoped. A capture receipt family may populate only `required_artifacts.<family_id>.receipt_paths`, `status`, `blockers`, `owner`, `captured_at`, and `redacted_identity_refs`, plus bounded count/diagnostic fields if the checker accepts them. The mapped promotion evidence remains incomplete when any family lacks checker-required production evidence, has stale target metadata, or carries a forbidden claim. The production-promotion checker remains the only authority that can accept the assembled evidence set.

Capture receipt mapping must not copy raw endpoint URLs, raw bucket names, raw prefixes, object keys, object payload samples, raw schema bodies, bookmarks, idempotency tokens, provider namespace identifiers, credentials, tokens, authorization headers, connection strings, or unrestricted namespace descriptions.

## Synthetic capture fixture output

`docs/fixtures/s3-production-evidence-capture/` contains the local fixture inputs and outputs for the default-off capture harness:

- `policy.synthetic-redacted.json` is a host-policy-shaped, redacted/hash-only policy fixture. It is approved only by the synthetic fixture path and does not authorize live S3 access.
- `receipt.synthetic-redacted.json` is the matching `s3-production-evidence-capture-receipt/v1` output. It contains only redacted/hash-only identities, marks `client_effects` as `none`, and keeps `production_supported=false`, `eligible_for_promotion=false`, and `non_promoting=true`.

Operators can regenerate the synthetic output with `scripts/check-s3-production-evidence-capture.sh --synthetic-fixture-output`. The generated receipt is capture-only evidence and remains non-promoting until a complete assembled `s3-production-promotion-evidence/v1` receipt passes `scripts/check-s3-production-promotion-evidence.sh`.

## Fixture corpus

`docs/fixtures/s3-production-promotion-corpus/manifest.json` enumerates the deterministic local fixture corpus for checker development. It includes one complete synthetic redacted fixture and negative fixtures for missing required families, stale evidence, wrong target revision/environment, raw-secret sentinels, raw namespace/object sentinels, unsupported adjacent capability claims, and premature production-support fields. The corpus is local-only, requires no live credentials, and must not enable default network access.

## Current support-label boundary

- repo-owned redacted artifact families are complete and checker-accepted;
- `eligible_for_promotion=true` is allowed for the promotion receipt;
- `production_supported=false` remains on the evidence receipt itself while the catalog/readiness support label is set only by `promote-s3-object-store-to-production`;
- data lake catalog integration and broad bucket enumeration remain out of scope.

## Secret and namespace boundary

Promotion artifacts may contain only redacted/hash-only endpoint, bucket, prefix, key, credential-ref, object identity, payload, schema, bookmark, idempotency, and run identities. They must not contain raw access keys, session tokens, credential-bearing URLs, unrestricted bucket listing, root scans, arbitrary keys, data-lake catalog claims, or raw object payload values.
