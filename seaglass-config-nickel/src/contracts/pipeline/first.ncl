# Contract for the Pipeline type.
# The top-level record uses `pipeline` for the nodes array (serde rename).
#
# `Pipeline` is the compatibility/import contract used by legacy fixtures.
# `PipelineStrict` is the authored durable-data contract; it rejects malformed
# primitives before Rust deserialization, then the strict evaluator runs pure
# graph/reference/order/state-machine invariants from Rust.

let Common = import "common.ncl" in

{
  _NonEmptyString = Common.NonEmpty,
  _Semver = Common.Semver,
  _Rfc3339Like = Common.Rfc3339Like,
  _NonNegativeInteger = Common.NonNegativeInteger,
  _PositiveInteger = Common.PositiveInteger,
  _ColorHex = Common.ColorHex,
  _FileFormat = Common.FileFormat,
  _OutputMode = Common.OutputModeCompatibility,
  _OutputModeStrict = Common.OutputModeStrict,
  _ValidationMode = Common.ValidationMode,

  _MaxU32 = 4294967295,

  _U32Index = fun label value =>
    if std.is_number value && value >= 0 && value <= _MaxU32 && value == std.number.floor value then
      value
    else
      std.contract.blame_with_message "expected a non-negative u32 integer" label,

  _Delimiter = fun label value =>
    if std.is_string value && std.string.length value == 1 then
      value
    else
      std.contract.blame_with_message "expected a single-character delimiter" label,

  _PositionStrict = {
    x | Number,
    y | Number,
  },

  _TransformationValidationStrict = {
    pattern | String | optional,
    message | String | optional,
    custom | String | optional,
  },

  _NodeExecutionState = fun label value =>
    if std.is_string value then
      let valid = ["idle", "running", "completed", "cached", "error"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: idle, running, completed, cached, error" label
    else
      std.contract.blame_with_message "expected a string" label,

  _PipelineStateEvent = fun label value =>
    if std.is_string value then
      let valid = ["start", "complete", "cache_hit", "fail", "reject", "retry", "mark_dirty", "reset", "cancel"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: start, complete, cache_hit, fail, reject, retry, mark_dirty, reset, cancel" label
    else
      std.contract.blame_with_message "expected a string" label,

  _pipeline_state_transition_allowed = fun transition =>
    let from = transition.from in
    let to = transition.to in
    let event = transition.event in
    (event == "start" && std.array.elem from ["idle", "completed", "cached"] && to == "running")
    || (event == "complete" && from == "running" && to == "completed")
    || (event == "cache_hit" && std.array.elem from ["idle", "running", "completed", "cached"] && to == "cached")
    || (event == "fail" && from == "running" && to == "error")
    || (event == "reject" && from == "idle" && to == "error")
    || (event == "retry" && from == "error" && to == "running")
    || (event == "mark_dirty" && std.array.elem from ["idle", "running", "completed", "cached", "error"] && to == "idle")
    || (event == "reset" && to == "idle")
    || (event == "cancel" && from == "running" && to == "idle"),

  _PipelineStateTransitionShape = {
    from | _NodeExecutionState,
    to | _NodeExecutionState,
    event | _PipelineStateEvent,
    message | _NonEmptyString | optional,
    reason | String | optional,
    input_hash | _NonNegativeInteger | optional,
    output_hash | _NonNegativeInteger | optional,
    dirty | Bool | optional,
  },

  _PipelineStateTransitionStrict = fun label value =>
    let transition = value | _PipelineStateTransitionShape in
    if _pipeline_state_transition_allowed transition then
      transition
    else
      std.contract.blame_with_message "unsupported pipeline state transition" label,

  _PipelineStateTraceStrict = {
    node_id | _NonEmptyString,
    initial | _NodeExecutionState | optional | default = "idle",
    "final" | _NodeExecutionState | optional,
    transitions | Array _PipelineStateTransitionStrict | optional | default = [],
  },

  _PipelineStateMachineStrict = {
    version | _Semver | optional | default = "0.1.0",
    node_traces | Array _PipelineStateTraceStrict | optional | default = [],
  },

  _Severity = fun label value =>
    if std.is_string value then
      let valid = ["error", "warning", "info"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: error, warning, info" label
    else
      std.contract.blame_with_message "expected a string" label,

  _LogLevel = fun label value =>
    if std.is_string value then
      let valid = ["trace", "debug", "info", "warn", "error"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: trace, debug, info, warn, error" label
    else
      std.contract.blame_with_message "expected a string" label,

  _MetadataStrict = {
    created_at | _Rfc3339Like | optional,
    description | String | optional,
    author | String | optional,
    name | _NonEmptyString | optional,
    version | String | optional,
    tags | Array _NonEmptyString | optional,
  },

  _ExecutionConfigStrict = {
    parallel | Bool | optional,
    batch_size_rows | _PositiveInteger | optional,
    log_level | _LogLevel | optional,
    cache_enabled | Bool | optional,
    memory_limit_mb | _PositiveInteger | optional,
    timeout_secs | _PositiveInteger | optional,
    validate_input | Bool | optional,
    validate_output | Bool | optional,
    enable_type_inference | Bool | optional,
  },

  _ValidationConfigStrict = {
    enabled | Bool | optional,
    stop_on_error | Bool | optional,
    max_errors_count | _NonNegativeInteger | optional,
    max_warnings_count | _NonNegativeInteger | optional,
    validate_types | Bool | optional,
    validate_ranges | Bool | optional,
    validate_formats | Bool | optional,
    validate_business_rules | Bool | optional,
    validate_references | Bool | optional,
  },

  _IoConfigStrict = {
    input_files | Array _NonEmptyString | optional,
    output_file | _NonEmptyString | optional,
    input_format | _FileFormat | optional,
    output_format | _FileFormat | optional,
    delimiter | _Delimiter | optional,
    excel_sheet_name | _NonEmptyString | optional,
    has_header | Bool | optional,
    parquet_options | { .. } | optional,
  },

  _SinkKind = fun label value =>
    if std.is_string value then
      let valid = ["memory", "local_file", "local_duckdb", "s3_object", "http_webhook", "postgres"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: memory, local_file, local_duckdb, s3_object, http_webhook, postgres" label
    else
      std.contract.blame_with_message "expected a string" label,

  _SinkWriteMode = fun label value =>
    if std.is_string value then
      let valid = ["create", "overwrite", "append", "upsert", "dry_run"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: create, overwrite, append, upsert, dry_run" label
    else
      std.contract.blame_with_message "expected a string" label,

  _SinkTargetStrict = {
    kind | _SinkKind,
    identity | _NonEmptyString,
    authority | _NonEmptyString | optional,
  },

  _SinkWritePolicyStrict = {
    mode | _SinkWriteMode,
    allow_overwrite | Bool | optional,
    require_idempotency | Bool | optional,
  },

  _SinkBoundsStrict = {
    max_rows | _PositiveInteger | optional,
    max_bytes | _PositiveInteger | optional,
  },

  _SinkSchemaColumnStrict = {
    name | _NonEmptyString,
    data_type | _NonEmptyString | optional,
    nullable | Bool | optional,
  },

  _SinkAcceptedSchemaStrict = {
    columns | Array _SinkSchemaColumnStrict,
