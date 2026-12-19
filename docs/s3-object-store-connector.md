# S3-compatible object-store connector (bounded production support)

Status: **production-supported trusted-native object-store adapter connector slice** named by checker-accepted `s3-production-promotion-evidence/v1` and the `promote-s3-object-store-to-production` support-label transition. This does not enable live object-store access by default and does not expand authority beyond the accepted endpoint, bucket, prefix, object, payload, idempotency, timeout/retry, and denied adjacent-capability scope.

This connector exercises the credentialed/networked source/sink path behind the provider endpoint seam. The host must grant every authority-bearing input before execution:

- `SourceRead` or `SinkWrite` for endpoint mode.
- `Network` for the approved S3-compatible endpoint.
- `CredentialRef` for a host-owned credential reference.
- Bucket and key-prefix allow-lists.
- Bounded `parquet` or `arrow_ipc` object payload format and ABI limits.
- Bounded prefix inventory/listing limits when using `list_s3_prefix_inventory`.
- Bounded incremental object-read/bookmark limits when using `read_s3_incremental_objects`: approved read mode, prefix, object count, per-object bytes, aggregate bytes, continuation, bookmark reference, and policy version identity.

Endpoint names:

- Provider: `s3-object-store`
- Object source: `read_s3_object`
- Prefix inventory source: `list_s3_prefix_inventory`
- Incremental object-read source: `read_s3_incremental_objects`
- Sink: `write_s3_object`

Common required parameters:

- `endpoint_url`
- `region`
- `bucket`
- `credential_ref`

Object read/write parameters:

- `key`
- `format`: `parquet` or `arrow_ipc`
- sink-only `write_mode`: `create_new` or `overwrite`
- sink optional `idempotency_key`

Prefix inventory parameters:

- `prefix`: non-root approved prefix ending in `/`
- `max_objects`: positive host-bounded maximum result count
- optional `continuation_after`: prior object key under the same approved prefix; receipts store only a hash

Incremental object-read parameters:

- `prefix`: non-root approved prefix ending in `/`
- `read_mode`: `full_scan`, `object_window`, or `bookmark_resume`
- `format`: `parquet` or `arrow_ipc`
- `max_objects`, `max_object_bytes`, and `max_aggregate_bytes`: positive host-bounded limits
- `policy_version`: host-owned policy identity bound into bookmark/receipt material
- optional `continuation_after`: prior object key under the same approved prefix
- optional `bookmark_ref`: host-owned opaque `s3-bookmark:` reference required for `bookmark_resume`; receipts store only a hash

An incremental read returns one table, not the objects' bytes. Every object in the window must be a whole file in the requested `format`; the connector decodes each one, refuses the window when an object's schema (column names, order, and types) differs from the first object's, appends the rows in key order, and encodes the result once as a single Parquet (Snappy) or Arrow IPC (uncompressed) file. The payload and receipt `rows=` field count table rows; `objects=` counts objects. Parquet footers are checked against the request's row limit before a column is decoded. Objects that are not readable files of the requested format fail closed, including Arrow IPC files compressed with LZ4 or ZSTD (Seaglass does not link those codecs) and Parquet files using codecs other than Snappy and gzip. An empty window returns no bytes and zero rows.

Raw access keys, secret access keys, bearer-token material, session tokens, passwords, unrestricted object keys, object payload samples, and connection strings are not accepted in endpoint parameters, docs, tests, logs, or receipts. Use a credential reference only.

Receipts store stable hashes for endpoint, region, bucket, key or prefix, continuation identity, credential reference, ETag/version, idempotency key, policy version, bookmark reference, next-bookmark identity, and object identity set. They do not contain raw credential values or unrestricted object keys. Prefix inventory and incremental object-read payloads are bounded data-plane outputs; operator docs and receipts stay hash/redaction-only.

Host adapter wiring:

- `ObjectStoreS3Client::in_memory(...)` is the deterministic no-network test constructor.
- `ObjectStoreS3Client::s3_compatible(...)` builds an S3-compatible object-store client from host-resolved authority: endpoint, region, bucket, resolved credential material, and explicit HTTP allowance.
- Endpoint parameters still carry only `credential_ref`; resolved credential material stays outside ABI params and is redacted in debug output.
- Provider policy validates capabilities, endpoint, bucket, prefix/key, inventory result limits, format, and payload limits before object-store calls.

## Production promotion boundary

S3 production support is active only because the support-label transition consumed checker-accepted `s3-production-promotion-evidence/v1` for connector id `s3-object-store`. Support bundles, deterministic provider seams, prefix inventory/listing tests, incremental object-read/bookmark tests, default-off `SEAGLASS_S3_LIVE_SMOKE=1` receipts, capture receipts, and assembler outputs remain non-promoting by themselves.

The accepted evidence set is release- and environment-scoped, redacted/hash-only, and includes target revision, release policy, support owner, captured-at/freshness metadata, prefix/namespace envelope, source/sink operation scope, credential-reference policy, network policy, timeout/retry/backoff/idempotency policy, observability artifacts, rollback/disable artifacts, negative fail-closed receipts, readiness/catalog integration, `production_supported=true`, and `promotion_gate=passed`. The checker rejects missing, stale, unredacted, cross-target, broad namespace, unsupported adjacent-capability, or incomplete evidence without echoing raw authority material.

Unsupported boundaries:

- production support outside the accepted bounded S3 target;
- live cloud credentialed smoke by default;
- unrestricted bucket listing, root scans, or arbitrary key access;
- raw credential parameters or object payload capture;
- bucket administration, IAM/KMS operations, lifecycle/eventing/replication behavior, or data lake catalog integration;
- relational transactions or exactly-once object-store delivery guarantees.

## Optional default-off live smoke

`scripts/check-s3-live-smoke.sh` is an operator-owned evidence harness for a real S3-compatible `head-object` check. It is safe in default local checks: without `SEAGLASS_S3_LIVE_SMOKE=1`, it exits 0 as a skipped check and performs no network I/O, bucket listing, object read, or object write.

Live mode requires host-owned policy, not committed credentials:

- `SEAGLASS_S3_ENDPOINT_URL`
- `AWS_REGION`
- `SEAGLASS_S3_BUCKET`
- `SEAGLASS_S3_ALLOWED_PREFIX`
- `SEAGLASS_S3_KEY`
- `SEAGLASS_S3_CREDENTIAL_REF`

If the AWS CLI needs resolved credential material, provide it through host-owned AWS mechanisms such as profile/config/environment/credential-process. Do not commit, log, or paste raw access keys, token material, passwords, or connection strings. The harness emits a redacted JSON receipt containing only status, object byte-count metadata, and identity hashes. This smoke is operational evidence only and cannot expand the supported target or authority.

## Verification

```bash
scripts/check-s3-live-smoke.sh --self-test
scripts/check-s3-live-smoke.sh
scripts/check-s3-production-promotion-evidence.sh
scripts/check-production-connector-catalog-fixture.sh
RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= RUSTC_BOOTSTRAP=1 \
  CARGO_TARGET_DIR=/home/brittonr/.cargo-target-io-plugin \
  cargo test -p seaglass-connector-s3 --lib
RUSTC_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= RUSTC_BOOTSTRAP=1 \
  CARGO_TARGET_DIR=/home/brittonr/.cargo-target-io-plugin \
  cargo test -p seaglass-pipeline --test provider_boundary s3_object_store
cairn validate --root .
cairn gate tasks promote-s3-object-store-to-production --root .
```

## Other object-store backends

The same provider core serves Google Cloud Storage and Azure Blob Storage. A backend changes
only the provider identity, the authority label, and the object identity fields the service
reports:

| Backend | Provider name (catalog id) | `bucket` parameter means | Object identity |
| --- | --- | --- | --- |
| S3-compatible | `s3-object-store` | bucket | ETag, version |
| Google Cloud Storage | `gcs-object-store` | bucket | generation |
| Azure Blob Storage | `azure-blob-object-store` | container | version, ETag |

Everything else is shared: capability checks (`SourceRead`/`SinkWrite`, `Network`,
`CredentialRef`), endpoint/bucket/prefix/format/payload-limit policy, bounded source and sink
semantics, incremental reads, and receipt redaction. Receipts name the backend and use its URI
scheme (`s3://`, `gs://`, `az://`) so an object identity cannot be misread as another cloud's.

Hosts construct the backend adapter with resolved credentials at their boundary:

- `ObjectStoreS3Client::gcs(endpoint, bucket, GcsResolvedCredentials)` takes service-account
  JSON.
- `ObjectStoreS3Client::azure_blob(endpoint, container, AzureBlobResolvedCredentials)` takes
  an account name and key.

Both credential wrappers redact their `Debug` output, and endpoint requests keep carrying
`credential_ref` only.

Both cloud backends stay `experimental`, with no live smoke harness and no production support
claim; their catalog entries list the unsupported boundaries.
