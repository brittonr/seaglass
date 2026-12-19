# Preserves tabular data I/O boundary

## Current status

Preserves text (`.pr`) and packed (`.prb`) are reserved, recognized extensions, but they are **not** arbitrary table file formats in Seaglass.

| Surface | `.pr` / `.prb` status | Authority |
| --- | --- | --- |
| Native tabular source | Unsupported, fail closed before path approval, file metadata, open, read, or DataFrame materialization | `seaglass-data-io` path gate and `seaglass-pipeline` source planners |
| Browser/in-memory tabular source | Unsupported, fail closed during selected-file metadata classification before `FileReader`, CSV fallback, parsing, command creation, or DataFrame materialization | `seaglass-web` browser import classifier, `seaglass-data-io` payload parser, and `seaglass-viewmodel` import adapter |
| Native eager tabular sink | Unsupported, fail closed before target creation, truncation, temporary-file creation, serialization, or replacement | `seaglass-data-io` and `seaglass-pipeline` sink planners |
| Native streaming tabular sink | Unsupported, fail closed before writer construction or temporary-file creation | `seaglass-pipeline` streaming sink policy |
| Pipeline/rule/mapping/catalog interchange | Supported only through the corresponding bounded, schema-selected adapter | Owning Rust DTO validator plus `seaglass-preserves` |
| Receipt identity | Supported only for already-redacted typed receipt projections; no implicit `.prb` write | Receipt DTO validation plus `seaglass-content-identity` |

The stable unsupported diagnostic states that Preserves is typed interchange only and names the requirements for any future table pilot. Selecting CSV explicitly does not bypass the gate when the requested source or target path ends in `.pr` or `.prb`. A rejection cannot claim a committed artifact or digest in a receipt.

Detection does not imply execution support. Preserves values may contain records, dictionaries, sets, nested values, annotations, or embedded values; none of those shapes supplies table semantics by itself.

JSON-projected interchange DTOs decode only bounded JSON-compatible Preserves
values: finite numbers, strings, booleans, null, sequences, and dictionaries
with unique string keys. Unknown records, symbols, duplicate keys, nonfinite
numbers, and integers outside 64-bit range fail closed. Tagged numeric records
from `serde_json/arbitrary_precision` are validated on decode; new encodings
normalize numbers to Preserves numeric atoms regardless of Cargo feature
unification. Envelope schema version and kind are checked before projection.

PipelineSpec Preserves interchange uses `seaglass.pipeline-spec.v2`: its payload
is a named-field dictionary, so optional I/O settings retain their meaning.
Version 1 serialized positional records with omitted optional fields and cannot
be decoded unambiguously; v1 inputs are rejected rather than guessed. Export a
pipeline through JSON or `.sg`, then serialize it to Preserves v2.

## Promotion requirements

A future schema-bound Preserves tabular source or sink pilot must be a separate reviewed change. It must provide all of the following before either extension enters an executable support matrix:

1. **A checked-in Preserves Schema contract** with an explicit envelope version and kind for one table representation. No catch-all fields or arbitrary-value flattening.
2. **Deterministic row and column semantics** covering column order, duplicate names, missing fields, nulls, empty tables, heterogeneous rows, and nested-value rejection or an explicit bounded projection.
3. **An authoritative logical-type mapping** between Preserves values and supported DataFrame types, including overflow, precision, timestamp, binary, and unsupported-type behavior.
4. **Explicit parser and materialization limits** for encoded bytes, nesting depth, atoms, collection entries, rows, columns, schema fields, and estimated memory.
5. **Canonicalization rules** defining whether canonical packed bytes identify the encoded table and how text input is normalized, without transferring digest ownership away from `seaglass-content-identity`.
6. **Atomic source/sink lifecycle behavior** proving malformed or over-budget input causes no partial materialization and failed sinks cause no creation, truncation, replacement, or temporary-file leak.
7. **Native and browser/WASM support decisions** with positive and negative parity fixtures for every promoted direction. Unsupported platform/direction combinations must remain explicit.
8. **Adversarial fixtures** for malformed encoding, wrong version/kind, annotations, embedded values, duplicate entries, noncanonical packed bytes, trailing values, schema drift, oversized input, and path/format mismatch.
9. **Receipt and report evidence** distinguishing unsupported, failed, and committed outcomes. Success may be reported only after the authoritative sink commit and digest steps complete.
10. **Lifecycle promotion evidence** updating the support matrix, operator documentation, Cairn requirements, focused tests, Clippy/format checks, and release-readiness evidence without weakening existing CSV, JSON, Parquet, Excel, or generated-XML behavior.

Until every applicable gate passes, `.pr` and `.prb` remain non-tabular interchange extensions and arbitrary table source/sink requests remain unsupported.
