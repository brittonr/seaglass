# Execution capability audit

Content-addressed pipeline provenance treats deterministic pipeline behavior separately from environment-dependent effects. This audit records the side-effect surfaces that must stay owned by runtime shells while pure core code receives explicit values, bytes, hashes, or backend handles.

The canonical inventory is executable in `seaglass-types::pipeline::execution_capabilities`; docs here mirror that inventory for operators and future runtime work.

| Capability | Status | Shell owner | Deterministic core boundary | Replay contract |
| --- | --- | --- | --- | --- |
| `clock` | supported | Runtime, web, and CLI shells capture wall-clock timestamps before calling deterministic constructors. | Pipeline fingerprints, refactor records, transcript grammar, and artifact replay validation take caller-provided time or omit time entirely. | Wall-clock timestamps are receipt metadata, not semantic pipeline identity inputs unless an execution option explicitly opts in. |
| `randomness_ids` | supported | Web/CLI shells mint UUIDs, docking IDs, validation IDs, fixture IDs, and session IDs before passing stable values inward. | Shared pipeline/refactor/provenance types store supplied identifiers and never mint random IDs. | Randomly minted identifiers must be materialized in durable inputs before fingerprinting or replay; core replay never calls an RNG. |
| `file_io` | supported | Native CLI/runtime/data-io shells open paths, read bytes, write outputs, and create backups. | Format support classification, fingerprints, provenance records, and transcript parsing operate on supplied data and metadata. | File bytes or content hashes become explicit inputs; path recognition alone is not executable support or replay authority. |
| `network_io` | preview | Connector, browser, RPC, and future sync shells own network clients and credentials. | Runtime identity, typed provenance, and transcript fixtures model network-derived data only after it is captured as typed inputs or redacted receipts. | Network observations must be captured as redacted typed artifacts or fixtures before deterministic replay; core pipeline identity does not perform network I/O. |
| `cache` | supported | Cache backends own storage, eviction, lookup, and write side effects. | Cache keys and typed provenance validation are pure comparisons over behavior/input/schema/report/execution-option identities. | Cache hits are advisory and must be rejected when typed artifact provenance mismatches expected behavior or schema. |
| `remote_execution` | future-only | A future remote execution shell will own dependency sync, transport, credentials, and remote scheduling. | Current code defines local content-addressed identities plus pure hash-addressed dependency sync preconditions. | Remote execution is not implemented; `RemoteDependencySyncPreconditions` must validate hash-addressed dependency availability before any future scheduler runs. |

## Current audited surfaces

- **Clock:** runtime export timestamp wrappers, web/viewmodel command constructors with `*_at` entry points, and file/cache cleanup helpers with `*_at` entry points.
- **Randomness/IDs:** `seaglass-web/src/ids.rs`, caller-provided refactor session IDs, and deterministic transcript fixture names.
- **File I/O:** `seaglass-data-io` file boundary helpers, the pipeline CSV/Parquet source-sink runtime matrix, and operator audit receipt artifacts.
- **Network I/O:** OMP browser dogfood evidence, connector readiness matrices, bounded native RPC, and bounded p2p dogfood profiles.
- **Cache:** `seaglass-pipeline` native cache, external cache replay validation, and the dogfood cache-regression profile.
- **Remote execution:** `docs/remote-dependency-sync.md`, `seaglass-types::pipeline::remote_dependency_sync`, typed artifact provenance records, and executable transcript fixtures for local replay.

## Guardrail

`validate_execution_capability_inventory(execution_capability_inventory())` fails if any required capability is missing, duplicated, lacks a shell owner, lacks a deterministic-core boundary, lacks current/planned surfaces, or lacks a replay contract. The test suite also keeps `remote_execution` at `future_only` so the audit cannot accidentally claim distributed runtime implementation.
