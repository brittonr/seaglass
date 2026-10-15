    strict | Bool | optional,
  },

  _NodeRoleKind = fun label value =>
    if std.is_string value then
      let valid = ["source", "transform", "sink", "compatibility", "unknown"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: source, transform, sink, compatibility, unknown" label
    else
      std.contract.blame_with_message "expected a string" label,

  _NodeRoleAuthority = fun label value =>
    if std.is_string value then
      let valid = ["declared", "inferred", "legacy_compatibility"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: declared, inferred, legacy_compatibility" label
    else
      std.contract.blame_with_message "expected a string" label,

  _NodeRoleOutputPolicy = fun label value =>
    if std.is_string value then
      let valid = ["emits_rows", "consumes_rows", "unknown"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: emits_rows, consumes_rows, unknown" label
    else
      std.contract.blame_with_message "expected a string" label,

  _NodeRoleMetadataStrict = {
    role | _NodeRoleKind,
    provider | _NonEmptyString,
    authority | _NodeRoleAuthority,
    accepted_schema | _SinkAcceptedSchemaStrict | optional,
    compatibility_node_id | _NonEmptyString | optional,
    output_policy | _NodeRoleOutputPolicy,
  },

  _SinkIntentStrict = {
    id | _NonEmptyString | optional,
    node_id | _NonEmptyString | optional,
    target | _SinkTargetStrict,
    format | _FileFormat,
    write_policy | _SinkWritePolicyStrict,
    bounds | _SinkBoundsStrict | optional,
    accepted_schema | _SinkAcceptedSchemaStrict | optional,
    role_metadata | _NodeRoleMetadataStrict | optional,
  },

  _TransformationStrict = {
    "type" | _NonEmptyString,
    column | _NonEmptyString | optional,
    description | String | optional,
    enabled | Bool | optional,
    params | { .. } | optional,
    where_clause | String | optional,
    validate | _TransformationValidationStrict | optional,
    output_mode | _OutputModeStrict | optional,
    index | _U32Index | optional,
  },

  _ValidationStrict = {
    name | _NonEmptyString,
    description | String | optional,
    expression | String | optional,
    column | _NonEmptyString | optional,
    severity | _Severity | optional,
    active | Bool | optional,
    where_clause | String | optional,
    enabled | Bool | optional,
    error_message | _NonEmptyString,
    mode | _ValidationMode | optional,
    index | _U32Index | optional,
    color | _ColorHex | optional,
    tags | Array _NonEmptyString | optional,
  },

  _NodeStrict = {
    id | _NonEmptyString,
    name | _NonEmptyString,
    input_source | _NonEmptyString | optional,
    join_source | _NonEmptyString | optional,
    position | _PositionStrict | optional,
    transformations | Array _TransformationStrict | optional,
    validations | Array _ValidationStrict | optional,
  },

  PipelineStrict = {
    version | _Semver | optional | default = "0.1.0",
    metadata | _MetadataStrict | optional,
    io | _IoConfigStrict | optional,
    execution | _ExecutionConfigStrict | optional,
    validation | _ValidationConfigStrict | optional,
    state_machine | _PipelineStateMachineStrict | optional,
    sinks | Array _SinkIntentStrict | optional,
    pipeline | Array _NodeStrict,
  },

  Metadata = {
    created_at | String | optional,
    description | String | optional,
    author | String | optional,
    tags | Array String | optional,
    # Accept extra fields (name, version, etc. from web UI format)
    ..
  },

  ExecutionConfig = {
    parallel | Bool | optional,
    batch_size_rows | Number | optional,
    log_level | _LogLevel | optional,
    cache_enabled | Bool | optional,
    memory_limit_mb | Number | optional,
    timeout_secs | Number | optional,
    validate_input | Bool | optional,
    validate_output | Bool | optional,
    enable_type_inference | Bool | optional,
    ..
  },

  ValidationConfig = {
    enabled | Bool | optional,
    stop_on_error | Bool | optional,
    max_errors_count | Number | optional,
    max_warnings_count | Number | optional,
    validate_types | Bool | optional,
    validate_ranges | Bool | optional,
    validate_formats | Bool | optional,
    validate_business_rules | Bool | optional,
    validate_references | Bool | optional,
    ..
  },

  IoConfig = {
    input_files | Array String | optional,
    output_file | String | optional,
    input_format | _FileFormat | optional,
    output_format | _FileFormat | optional,
    delimiter | String | optional,
    excel_sheet_name | String | optional,
    has_header | Bool | optional,
    # Accept extra fields (encoding, etc. from web UI format)
    ..
  },

  Transformation = {
    "type" | String,
    column | String | optional,
    description | String | optional,
    enabled | Bool | optional,
    params | { .. } | optional,
    where_clause | String | optional,
    validate | { .. } | optional,
    output_mode | _OutputMode | optional,
    index | Number | optional | default = 0,
    # Accept transform-specific top-level params for legacy authored fixtures.
    ..
  },

  Validation = {
    name | String,
    description | String | optional,
    expression | String | optional,
    column | String | optional,
    severity | _Severity | optional,
    active | Bool | optional,
    where_clause | String | optional,
    enabled | Bool | optional,
    error_message | String | optional,
    mode | _ValidationMode | optional,
    index | Number | optional | default = 0,
    color | String | optional,
    tags | Array String | optional,
    # Accept extra fields — serde skips unknown fields.
    ..
  },

  Node = {
    id | String,
    name | String,
    input_source | String | optional,
    join_source | String | optional,
    position | { .. } | optional,
    transformations | Array Transformation | optional,
    validations | Array Validation | optional,
    # Accept extra fields (e.g., legacy `validation` object from web UI format).
    # The pipeline engine handles unknown fields gracefully via serde skip.
    ..
  },

  Pipeline = {
    version | String | optional,
    metadata | Metadata | optional,
    io | IoConfig | optional,
    execution | ExecutionConfig | optional,
    validation | ValidationConfig | optional,
    pipeline | Array Node,
    # Accept extra fields (e.g., `nodes` alias from web UI)
    ..
  },

  NodeExecutionState = _NodeExecutionState,
  PipelineStateEvent = _PipelineStateEvent,
  PipelineStateTransition = _PipelineStateTransitionStrict,
  PipelineStateTrace = _PipelineStateTraceStrict,
  PipelineStateMachine = _PipelineStateMachineStrict,
}
