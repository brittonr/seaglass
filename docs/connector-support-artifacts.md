# Connector support artifact bundle

Seaglass connector support artifacts are deterministic, redacted operator evidence bundles for connector troubleshooting and future promotion review. They do **not** make any credentialed/networked connector production supported.

## Bundle schema

Every support bundle fixture uses schema version `connector-support-bundle/v1` and contains:

| Field | Meaning |
| --- | --- |
| `schema_version` | Literal schema version for checker compatibility. |
| `connector_id` | Catalog connector id such as `s3-object-store`, `http-webhook`, or `postgres-database`. |
| `provider_id` | Runtime provider id. |
| `endpoint_mode` | `source`, `sink`, `inventory`, `schema`, or `smoke`. |
| `run_class` | Stable class for the run, for example `default_off_smoke`, `focused_provider_test`, or `pipeline_boundary_test`. |
| `error_class` | Stable error taxonomy value; `none` for successful evidence. |
| `retry` | Host-owned retry/backoff summary with `attempts`, `max_attempts`, `backoff_policy`, and `timeout_ms`. |
| `counts` | Bounded row/object/byte counters. |
| `authority_hashes` | Hash-only authority identities such as endpoint, bucket, prefix, credential-ref, query, table, template, or response-contract hashes. |
| `artifact_refs` | Repo-local docs/scripts/tests that produced the evidence. |
| `diagnostics` | Operator diagnostics with redacted labels only; never raw authority material. Diagnostics must include `message_class`, `redaction`, `operator_denial`, `schema_discovery`, and `next_action`. |
| `captured_at` | UTC ISO-8601 timestamp for the fixture receipt; checker rejects stale timestamps before the fixture freshness floor. |
| `production_supported` | Always `false` for current experimental connector artifacts. |

The fixture set also carries a top-level `freshness` object with `policy=current-non-promoting-fixture`, `evidence_not_before=2026-05-16`, and `production_promoting=false`. The checker requires that every bundle `captured_at` date is on or after that freshness floor, so old support artifacts cannot silently satisfy future connector readiness claims.

## Error taxonomy

Allowed `error_class` values are:

- `none`
- `policy_denied`
- `credential_ref_denied`
- `network_denied`
- `schema_drift`
- `contract_drift`
- `row_limit_exceeded`
- `byte_limit_exceeded`
- `retry_exhausted`
- `unsupported_mode`
- `adapter_unavailable`

## Redaction rules

Support bundles must not contain raw credentials, URLs, headers, cookies, DSNs, SQL, object keys, request bodies, response bodies, page tokens, or connection strings. Authority-bearing identities are represented only by stable hash fields ending in `_hash` or by bounded repo-local artifact references.

## Operator diagnostics

The diagnostics block is the operator handoff for accepted, denied, schema-drift, and default-off live-smoke states. It must name the stable denial class or unsupported boundary, tell the operator which hash-only fields to inspect, and say whether schema discovery was accepted or rejected. It must also state that denied requests fail before connector clients read or write external state. S3 diagnostics reference endpoint/bucket/prefix/key hashes; HTTP/webhook diagnostics reference template/endpoint/response-contract/page-handle hashes; Postgres diagnostics reference endpoint/database/schema/table/query/cursor/bookmark/transaction hashes.

## Retry/backoff fields

Retry evidence is descriptive and host-owned. Bundles record only bounded numbers and policy names:

```json
{
  "attempts": 1,
  "max_attempts": 3,
  "backoff_policy": "bounded_exponential_jitter",
  "timeout_ms": 5000
}
```

The artifact bundle is promotion evidence input only. Connector-specific OpenSpecs must still satisfy the production promotion gate before any production/SLA support claim.

## Verification

Run:

```bash
scripts/check-connector-support-artifacts.sh
scripts/check-connector-readiness-summary.sh --json > /tmp/seaglass-connector-readiness-summary.json
scripts/check-connector-readiness-summary.sh --validate-json /tmp/seaglass-connector-readiness-summary.json
scripts/check-connector-readiness-matrix.sh
```

The fixture covers S3, HTTP/webhook, and Postgres support bundles only. Local DuckDB remains local-only and does not require the experimental credentialed/networked support artifact bundle.
