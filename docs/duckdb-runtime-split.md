# DuckDB runtime split

Seaglass currently supports only a **local static-native DuckDB** provider. Browser/Node DuckDB-Wasm and MotherDuck/remote DuckDB are separate future profiles, not extensions of the local-only support claim.

## Profiles

| Profile | Status | Authority | Default network | Credential model | Evidence boundary |
| --- | --- | --- | --- | --- | --- |
| Local static-native DuckDB | local-only fixture | Host-approved filesystem paths only | No | No credential refs | Existing local provider/pipeline tests only |
| Browser/Node DuckDB-Wasm | planned spike | Browser/Node runtime memory or host-approved artifacts | No by default | No raw credentials; no host filesystem authority by default | Must prove deterministic in-memory/artifact reads in the target runtime |
| MotherDuck/remote DuckDB | planned spike | Host-approved endpoint/database/network | No by default; live checks default-off | Credential-ref only; no raw DSNs/tokens | Must prove redacted/hash-only receipts and connector-specific policy |

## First-spike acceptance criteria

### Browser/Node DuckDB-Wasm

A DuckDB-Wasm spike is acceptable only when it proves all of these without live network or credentials:

1. Runs in the target browser or Node/WASM runtime with explicit runtime/version notes.
2. Reads only bounded in-memory data or host-approved artifact bytes.
3. Produces deterministic Arrow/Parquet/table output for a fixed fixture.
4. Captures cache/storage constraints without assuming host filesystem authority.
5. Emits a redacted receipt with runtime profile, artifact hash, row count, byte count, and no raw data values.
6. Keeps support status non-production and separate from local static-native DuckDB.

### MotherDuck/remote DuckDB

A MotherDuck or remote DuckDB spike is acceptable only when it proves all of these behind default-off host authority:

1. Uses credential-ref-only auth and rejects raw DSNs, passwords, tokens, and credential-bearing URLs.
2. Requires host-approved endpoint/database identity before any network call.
3. Runs live checks only behind explicit opt-in environment policy.
4. Emits redacted/hash-only endpoint, database, credential-ref, query/table, retry, timeout, and row/byte receipts.
5. Documents network, cache, extension, and data-egress boundaries separately from local DuckDB.
6. Keeps support status experimental/non-production until a future connector-specific promotion OpenSpec.

## Non-conflation rule

Local DuckDB evidence must not be reused to claim browser-WASM or MotherDuck support. Each profile needs its own OpenSpec, runtime probe, redaction checks, readiness/catalog markers, and promotion blockers.

## Evidence reuse guard

Any future change that mentions DuckDB-Wasm, MotherDuck, or remote DuckDB must include new evidence for that profile. The following evidence is insufficient by itself:

- local DuckDB provider tests;
- local filesystem path policy receipts;
- local append/overwrite sink behavior;
- local-only catalog/readiness status.

A reviewer or checker should reject claims that browser-WASM or MotherDuck support is derived from local static-native DuckDB evidence without profile-specific runtime, authority, redaction, and default-off live-network proof.

## Blockers preserved

- Local DuckDB remains `local-only`.
- DuckDB-Wasm remains unsupported until a browser/Node runtime spike proves bounded deterministic reads without credential dependency.
- MotherDuck/remote DuckDB remains unsupported until a credential-ref-only, host-approved, default-off network spike exists.
- No DuckDB profile receives a production/SLA claim from this split plan.
