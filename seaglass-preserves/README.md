# seaglass-preserves

Pure, bounded Preserves text/packed interchange for Seaglass DTO owners.

The crate owns transfer-syntax parsing, structural limits, canonical packed bytes,
and a versioned envelope. Domain crates still own DTO validation, policy, redaction,
and all filesystem/browser/process effects. Preserves schema conformance does not
grant runtime capabilities or imply tabular data-file support.
