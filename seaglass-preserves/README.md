# seaglass-preserves

Pure, bounded Preserves text/packed interchange for Seaglass DTO owners.

The crate owns transfer-syntax parsing, structural limits, canonical packed bytes,
and a versioned envelope. Domain crates still own DTO validation, policy, redaction,
and all filesystem/browser/process effects. Preserves schema conformance does not
grant runtime capabilities or imply tabular data-file support.

DTO owners using `serde_json::Value` projections must pair
`encode_json_preserves` with `decode_json_preserves`. The encoder normalizes
numeric atoms independently of `serde_json/arbitrary_precision`; the decoder
rejects non-JSON values and verifies the envelope profile before projecting.
Fixed-shape Preserves DTOs continue to use the generic typed codec.
