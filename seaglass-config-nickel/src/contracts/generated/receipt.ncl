# Generated from Rust-owned Seaglass DTO contract metadata.
# Do not edit by hand; update derivation.rs and refresh.

let rec
  _AuditDigest = {
    algorithm | (fun label value => if std.is_string value && std.array.elem value ["blake3-256"] then value else std.contract.blame_with_message "unexpected enum tag" label),
    hex | (fun label value => if std.is_string value && std.string.length value == 64 && std.string.is_match "^[0-9a-f]+$" value then value else std.contract.blame_with_message "expected BLAKE3 hex digest" label),
  },
  _ExecutionFacts = {
    first_input_file_size_bytes | (fun label value => if std.is_number value && value >= 0 && value == std.number.floor value then value else std.contract.blame_with_message "expected a non-negative integer" label) | optional,
    first_input_file_size_source | String,
    first_input_file_size_unavailable_reason | String | optional,
    streaming_chunk_estimate | _StreamingChunkEstimate,
  },
  _ExecutionFailureReceipt = {
    cache_hits | (fun label value => if std.is_number value && value >= 0 && value == std.number.floor value then value else std.contract.blame_with_message "expected a non-negative integer" label),
    cache_misses | (fun label value => if std.is_number value && value >= 0 && value == std.number.floor value then value else std.contract.blame_with_message "expected a non-negative integer" label),
    diagnostics | Array String,
    error | String,
    execution_timestamp | (fun label value => if std.is_string value && std.string.is_match "^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}" value then value else std.contract.blame_with_message "expected RFC3339-like timestamp" label),
    facts | _ExecutionFacts,
    failed_phase | String,
    nodes | Array Dyn,
    options | Dyn,
    pipeline_digest | _AuditDigest,
    schema_version | (fun label value => if value == 1 then value else std.contract.blame_with_message "unexpected schema version" label),
  },
  _ExecutionReceipt = {
    cache_hits | (fun label value => if std.is_number value && value >= 0 && value == std.number.floor value then value else std.contract.blame_with_message "expected a non-negative integer" label),
    cache_misses | (fun label value => if std.is_number value && value >= 0 && value == std.number.floor value then value else std.contract.blame_with_message "expected a non-negative integer" label),
    diagnostics | Array String,
    execution_timestamp | (fun label value => if std.is_string value && std.string.is_match "^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}" value then value else std.contract.blame_with_message "expected RFC3339-like timestamp" label),
    facts | _ExecutionFacts,
    nodes | Array Dyn,
    options | Dyn,
    output_digest | _AuditDigest,
    pipeline_digest | _AuditDigest,
    plan | Dyn,
    run_id | String,
    schema_version | (fun label value => if value == 1 then value else std.contract.blame_with_message "unexpected schema version" label),
  },
  _StreamingChunkEstimate = {
    chunks | (fun label value => if std.is_number value && value >= 0 && value == std.number.floor value then value else std.contract.blame_with_message "expected a non-negative integer" label) | optional,
    kind | (fun label value => if std.is_string value && std.array.elem value ["known", "unknown"] then value else std.contract.blame_with_message "unexpected enum tag" label),
    reason | String | optional,
  }
in
{
  AuditDigest = _AuditDigest,
  ExecutionFacts = _ExecutionFacts,
  ExecutionFailureReceipt = _ExecutionFailureReceipt,
  ExecutionReceipt = _ExecutionReceipt,
  StreamingChunkEstimate = _StreamingChunkEstimate,
}
