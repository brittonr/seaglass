# Hash-addressed dependency sync preconditions

Remote execution remains future-only. This document specifies the preconditions a future remote-execution shell must satisfy before it schedules any remote pipeline work; it does not implement a distributed runtime, network transport, cache backend, or credential flow.

The executable contract lives in `seaglass-types::pipeline::remote_dependency_sync`.

## Scheduling gate

A future remote scheduler may only schedule remote work after it has a valid `RemoteDependencySyncPreconditions` record:

- `schema_version = 1` (`REMOTE_DEPENDENCY_SYNC_SCHEMA_VERSION`)
- pipeline behavior fingerprint, including canonicalization metadata, hash algorithm, and hash
- execution-options fingerprint, including canonicalization metadata, hash algorithm, and hash
- at least one dependency record
- explicit scheduler capability name
- explicit transport/sync capability name
- explicit credential boundary description

This gate is intentionally pure. Runtime shells may use network clients, caches, credentials, or remote blob stores to establish availability, but the core record only stores the outcome.

## Dependency record

Each `HashAddressedRemoteDependency` records:

| Field | Meaning |
| --- | --- |
| `dependency_id` | Stable dependency identifier within the precondition record. Duplicate IDs are rejected. |
| `kind` | One of `input_artifact`, `node_output`, `validation_report`, `cache_entry`, or `transcript_fixture`. |
| `fingerprint` | Canonicalization metadata, hash algorithm, and expected content hash. |
| `typed_provenance_schema` | Schema contract for the artifact/provenance record that describes the dependency. |
| `produced_by_node_id` | Optional node that produced the dependency, when applicable. |
| `required` | Whether missing availability blocks scheduling. |
| `availability` | Shell-observed status: `available`, `missing`, or `mismatched`. |

## Failure semantics

Validation fails closed when:

- the precondition schema version is unsupported
- any required hash metadata is missing
- the dependency list is empty
- scheduler, transport, or credential-boundary capability fields are empty
- a dependency ID is missing or duplicated
- a dependency lacks typed provenance schema
- a required dependency is `missing`
- any dependency is `mismatched`

Optional missing dependencies are allowed only for warm-cache or advisory inputs that are not required for correctness. They must still carry a typed provenance schema and expected hash so later availability can be verified without changing the contract.

## Non-goals

This slice does not:

- choose peers
- open network connections
- copy blobs
- read/write cache entries
- inspect credentials
- execute pipeline nodes remotely

Those remain shell-owned capabilities. The value of this contract is that future remote execution has a deterministic, reviewable precondition record before side effects begin.
