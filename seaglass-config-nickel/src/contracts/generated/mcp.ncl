# Generated from Rust-owned Seaglass DTO contract metadata.
# Do not edit by hand; update derivation.rs and refresh.

let rec
  _McpAgentError = {
    entity | String | optional,
    kind | (fun label value => if std.is_string value && std.array.elem value ["Execution", "Internal", "PermissionDenied", "Serialization", "StaleState", "UnsupportedOperation", "Validation"] then value else std.contract.blame_with_message "unexpected enum tag" label),
    message | String,
    path | String | optional,
    retryable | Bool,
  },
  _McpResourceResponse = {
    content | Dyn,
    mime_type | (fun label value => if std.is_string value && std.string.is_match "^[A-Za-z0-9!#$&^_.+-]+/[A-Za-z0-9!#$&^_.+-]+$" value then value else std.contract.blame_with_message "expected MIME-like string" label),
    uri | (fun label value => if std.is_string value && std.string.is_match "^[A-Za-z][A-Za-z0-9+.-]*:.+$" value then value else std.contract.blame_with_message "expected URI-like string" label),
  },
  _McpToolCall = {
    arguments | Dyn | optional,
    name | (fun label value => if std.is_string value && std.string.length (std.string.trim value) > 0 then value else std.contract.blame_with_message "expected a non-empty string" label),
  },
  _McpToolResponse = {
    content | Dyn,
  }
in
{
  McpAgentError = _McpAgentError,
  McpResourceResponse = _McpResourceResponse,
  McpToolCall = _McpToolCall,
  McpToolResponse = _McpToolResponse,
}
