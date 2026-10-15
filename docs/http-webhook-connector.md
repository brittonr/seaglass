# HTTP/webhook connector (bounded production support)

Status: **production-supported trusted-native HTTP client seam for the bounded HTTP/webhook source/sink slice** named by checker-accepted `http-webhook-production-promotion-evidence/v1` and the `promote-http-webhook-to-production` support-label transition. This does not enable live network access by default and does not expand authority beyond the accepted request template, endpoint class, response-contract, pagination/domain, timeout/retry, idempotency, rollback/disable, and denied adjacent-capability scope.

## Status

- Provider id: `http-webhook`
- Source endpoint: `read_http_template`
- Sink endpoint: `deliver_webhook_template`
- Adapter status: trusted-native client seam
- Support status: supported for the bounded accepted target
- Default live network: no

## Authority model

The host owns all authority-bearing inputs before any client call:

- request template id, not arbitrary request construction;
- endpoint id, not a raw URL;
- method allow-list (`GET` or approved `POST` for sources; `POST` for sinks);
- content-type allow-list;
- bounded timeout and retry policy;
- `credential_ref` when auth is required;
- accepted response status allow-list;
- approved source response contract id, response-shape id, row envelope, schema hash, max rows, max shaped bytes, and drift policy;
- approved pagination mode (`none`, `page_token`, or `cursor`) and optional opaque host-owned page handle for source reads;
- request/response byte limits;
- sink idempotency-key policy.

Endpoint params must not contain raw URLs, headers, cookies, request bodies, API credentials, raw page tokens, DSNs, connection strings, or secret-shaped material. Receipts store only hashes for template, endpoint, method, content type, retry policy, credential reference, idempotency key, response contract, pagination mode, page handle, response reference, and delivery reference.

## Source semantics

`read_http_template` performs a bounded read from a host-approved HTTP request template. Source calls require a host-approved response contract (`response_contract_id`), response-shape descriptor (`response_shape_id`), row envelope (`json_array`, `json_object_rows`, `ndjson`, or `csv_header`), expected schema hash, max row count, shaped-byte limit, pagination mode, and optional host-owned page handle before returning a structured data-plane artifact. The provider validates response status, content type, UTF-8 text, envelope parse, row count, shaped bytes, schema identity, contract id, pagination mode, and page-handle policy through the deterministic client seam. Receipts include only redacted/hash-only template, endpoint, method, content type, retry, response-shape, response-contract, pagination, page-handle, response-reference, byte, row, schema, and data-hash metadata.

Bounded pagination supports approved `none`, `page_token`, and `cursor` handles only inside the accepted response-contract scope. It does not add streaming, crawling, polling, arbitrary SaaS adapters, browser automation, or response schemas outside the accepted contract.

## Sink semantics

`deliver_webhook_template` delivers a bounded payload to a host-approved webhook/API template. Sinks require `POST`, a bounded payload, an accepted response status, and a valid idempotency key when policy requires it. There is no transactional, exactly-once, public inbound webhook server, or delivery-infrastructure guarantee.

## Production promotion boundary

HTTP/webhook production support is active only because the support-label transition consumed checker-accepted `http-webhook-production-promotion-evidence/v1` for connector id `http-webhook`. Support bundles, deterministic client-seam tests, response-contract fixtures, bounded pagination tests, default-off `SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1` receipts, live-smoke receipt validation, and assembler outputs remain non-promoting by themselves.

The accepted evidence set is release- and environment-scoped, redacted/hash-only, and includes target revision, release policy, support owner, captured-at/freshness metadata, response-contract scope, pagination/domain envelope, source/sink operation scope, credential-reference policy, network policy, timeout/retry/backoff/idempotency policy, observability artifacts, rollback/disable artifacts, negative fail-closed receipts, readiness/catalog integration, `production_supported=true`, and `promotion_gate=passed`. The checker rejects missing, stale, unredacted, response-contract-drifted, cross-target, overbroad URL/domain, unsupported adjacent-capability, or incomplete evidence without echoing raw authority material.

## Optional default-off live smoke

Operators can collect bounded live HTTP/webhook evidence with:

```bash
scripts/check-http-webhook-live-smoke.sh --self-test
scripts/check-http-webhook-live-smoke.sh
```

The test harness also exposes a default-off integration rail that validates receipt redaction before running the ignored live test:

```bash
scripts/check-http-webhook-live-integration-harness.sh
```

By default, the harness exits successfully as skipped and performs no network I/O. Live mode requires explicit host opt-in and policy:

```text
SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1
SEAGLASS_HTTP_WEBHOOK_MODE=source|sink
SEAGLASS_HTTP_WEBHOOK_TEMPLATE_ID
SEAGLASS_HTTP_WEBHOOK_ENDPOINT_ID
SEAGLASS_HTTP_WEBHOOK_APPROVED_URL
SEAGLASS_HTTP_WEBHOOK_METHOD=GET|HEAD|POST
SEAGLASS_HTTP_WEBHOOK_CONTENT_TYPE
SEAGLASS_HTTP_WEBHOOK_EXPECT_STATUS
SEAGLASS_HTTP_WEBHOOK_TIMEOUT_SECS
SEAGLASS_HTTP_WEBHOOK_MAX_RESPONSE_BYTES
SEAGLASS_HTTP_WEBHOOK_CREDENTIAL_REF
SEAGLASS_HTTP_WEBHOOK_IDEMPOTENCY_KEY     # required for sink mode
SEAGLASS_HTTP_WEBHOOK_PAYLOAD_FILE        # optional bounded sink payload file
SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE_RECEIPT  # optional receipt path
```

The harness uses host-owned HTTP client configuration for any resolved credential material. It prints only redacted/hash-only receipts and rejects secret-shaped URL, credential, cookie, header, body, DSN, or connection-string material before live network I/O. This smoke is operational evidence only and cannot expand the supported target, response-contract scope, or authority.

## Unsupported boundaries

This connector does not provide:

- production support outside the accepted bounded HTTP/webhook target;
- default live network execution;
- arbitrary URL access or broad internet egress;
- raw URL/header/cookie/body/credential parameters;
- OAuth/browser consent flows;
- SaaS-specific adapters outside accepted response-contract scope;
- scraping, crawling, streaming, or polling;
- GraphQL introspection, browser automation, or public inbound webhook server behavior;
- transactional or exactly-once delivery guarantees.

## Verification

Run focused deterministic checks:

```bash
RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= RUSTC_BOOTSTRAP=1 \
  CARGO_TARGET_DIR=/home/brittonr/.cargo-target-io-plugin \
  cargo test -p seaglass-connector-http-webhook --lib

RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= RUSTC_BOOTSTRAP=1 \
  CARGO_TARGET_DIR=/home/brittonr/.cargo-target-io-plugin \
  cargo test -p seaglass-pipeline --test provider_boundary http_webhook

scripts/check-http-webhook-production-promotion-evidence.sh
scripts/check-production-connector-catalog-fixture.sh
scripts/check-connector-readiness-matrix.sh
cairn validate --root .
cairn gate tasks promote-http-webhook-to-production --root .
```
