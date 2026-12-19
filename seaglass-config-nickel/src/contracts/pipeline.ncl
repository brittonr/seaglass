# Contract for the Pipeline type.
# The top-level record uses `pipeline` for the nodes array (serde rename).
#
# `PipelineStrict` validates authored durable pipeline data before Rust
# deserialization. Graph and registry invariants are checked by the evaluator.

let Common = import "common.ncl" in

{
  _NonEmptyString = Common.NonEmpty,
  _Semver = Common.Semver,
  _Rfc3339Like = Common.Rfc3339Like,
  _ColorHex = Common.ColorHex,
  _FileFormat = Common.FileFormat,
  _OutputModeStrict = Common.OutputModeStrict,
  _ValidationMode = Common.ValidationMode,
  _ProviderEndpointStrict = Common.ProviderEndpointStrict,
  _ProviderEndpointMapStrict = Common.ProviderEndpointMapStrict,
  _ProviderTransformParamsStrict = Common.ProviderTransformParamsStrict,
  _StringSelectors = Common.StringSelectors,
  _NodeRoleStrict = Common.NodeRoleStrict,

  _MaxU32 = 4294967295,

  _U32Index = fun label value =>
    if std.is_number value && value >= 0 && value <= _MaxU32 && value == std.number.floor value then
      value
    else
      std.contract.blame_with_message "expected a non-negative u32 integer" label,

  _PositiveU32 = fun label value =>
    if std.is_number value && value > 0 && value <= _MaxU32
       && std.number.is_integer value then value
    else std.contract.blame_with_message "expected a positive u32 integer" label,

  # A delimiter is one character; the names the CSV loader also accepts (comma,
  # semicolon, tab, pipe, and the two-character \t) normalize to that character so a
  # JSON-derived document reads the same after conversion.
  _Delimiter = fun label value =>
    let resolved =
      if std.is_string value then
        let lowered = std.string.lowercase value in
        if lowered == "comma" then ","
        else if lowered == "semicolon" then ";"
        else if lowered == "tab" then "\t"
        else if lowered == "\\t" then "\t"
        else if lowered == "pipe" then "|"
        else value
      else
        value
    in
    if std.is_string resolved && std.string.length resolved == 1 then
      resolved
    else
      std.contract.blame_with_message "expected a single-character delimiter (or comma, semicolon, tab, pipe)" label,

  _ParquetCompression = fun label value =>
    if std.is_string value && std.array.elem value ["snappy", "uncompressed"] then value
    else std.contract.blame_with_message "expected one of: snappy, uncompressed" label,

  _RejectStateMachine = fun label value =>
    std.contract.blame_with_message "state_machine: not supported by the typed pipeline runtime" label,
  _RejectSinks = fun label value =>
    std.contract.blame_with_message "sinks: not supported by the typed pipeline runtime" label,

  _PositionStrict = {
    x | Number,
    y | Number,
  },

  _TransformationValidationStrict = {
    pattern | String | optional,
    message | String | optional,
    custom | String | optional,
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
    batch_size_rows | _PositiveU32 | optional,
    log_level | _LogLevel | optional,
    cache_enabled | Bool | optional,
    memory_limit_mb | _PositiveU32 | optional,
    timeout_secs | _PositiveU32 | optional,
    validate_input | Bool | optional,
    validate_output | Bool | optional,
    enable_type_inference | Bool | optional,
  },

  _ValidationFailureMode = fun label value =>
    if std.is_string value then
      let valid = ["keep", "split"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: keep, split" label
    else
      std.contract.blame_with_message "expected a string" label,

  _ValidationConfigStrict = {
    enabled | Bool | optional,
    stop_on_error | Bool | optional,
    max_errors_count | _U32Index | optional,
    max_warnings_count | _U32Index | optional,
    rejected_output | _NonEmptyString | optional,
    on_failure | _ValidationFailureMode | optional,
    validate_types | Bool | optional,
    validate_ranges | Bool | optional,
    validate_formats | Bool | optional,
    validate_business_rules | Bool | optional,
    validate_references | Bool | optional,
  },

  _IoConfigStrict = {
    input_files | Array _NonEmptyString | optional,
    output_file | _NonEmptyString | optional,
    source_endpoint | _ProviderEndpointStrict | optional,
    sink_endpoint | _ProviderEndpointStrict | optional,
    source_endpoints | _ProviderEndpointMapStrict | optional,
    sink_endpoints | _ProviderEndpointMapStrict | optional,
    input_format | _FileFormat | optional,
    output_format | _FileFormat | optional,
    delimiter | _Delimiter | optional,
    excel_sheet_name | _NonEmptyString | optional,
    has_header | Bool | optional,
    parquet_options | { compression | _ParquetCompression | optional } | optional,
    json_row_pointer | String | optional,
    json_column_paths | _StringSelectors | optional,
    xml_row_path | String | optional,
    xml_column_paths | _StringSelectors | optional,
  },


  _TransformationParamsStrict = fun label value =>
    if std.is_record value then
      std.record.map (fun _field param =>
        if std.is_string param then param
        else std.contract.blame_with_message "expected a string transformation parameter" label
      ) value
    else std.contract.blame_with_message "expected a record of string transformation parameters" label,

  _TransformationStrict = {
    "type" | _NonEmptyString,
    column | _NonEmptyString | optional,
    description | String | optional,
    enabled | Bool | optional,
    params | _TransformationParamsStrict | optional,
    where_clause | String | optional,
    validate | _TransformationValidationStrict | optional,
    output_mode | _OutputModeStrict | optional,
    index | _U32Index | optional,
  },

  _ProviderTransformStepStrict = {
    "type" | _NonEmptyString,
    column | _NonEmptyString | optional,
    description | String | optional,
    enabled | Bool | optional,
    params | _ProviderTransformParamsStrict,
    where_clause | String | optional,
    validate | _TransformationValidationStrict | optional,
    output_mode | _OutputModeStrict | optional,
    index | _U32Index | optional,
  },

  _TransformationStepStrict = fun label value =>
    if std.is_record value && std.record.has_field "type" value && value."type" == "ProviderTransform" then
      value | _ProviderTransformStepStrict
    else
      value | _TransformationStrict,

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

  # Tagged node references disambiguate IDs such as "original" and "file".
  # Scalar sources remain supported for existing authored Nickel pipelines.
  _InputSourceStrict = fun label value =>
    if std.is_string value && std.string.length value > 0 then
      if value == "Original" || value == "File" then
        std.contract.blame_with_message "noncanonical input source: use lowercase original or file" label
      else value
    else if std.is_record value
            && std.array.length (std.record.fields value) == 1
            && (std.record.has_field "Node" value || std.record.has_field "NodeUnmatched" value)
            && (if std.record.has_field "Node" value then
                  std.is_string value.Node && std.string.length value.Node > 0
                else std.is_string value.NodeUnmatched && std.string.length value.NodeUnmatched > 0)
    then value
    else std.contract.blame_with_message "expected a non-empty source string or a single Node/NodeUnmatched string tag" label,

  _NodeStrict = {
    id | _NonEmptyString,
    name | _NonEmptyString,
    role | _NodeRoleStrict | optional,
    input_source | _InputSourceStrict | optional,
    join_source | _InputSourceStrict | optional,
    position | _PositionStrict | optional,
    transformations | Array _TransformationStepStrict | optional,
    validations | Array _ValidationStrict | optional,
  },

  PipelineStrict = {
    version | _Semver | optional | default = "0.1.0",
    metadata | _MetadataStrict | optional,
    io | _IoConfigStrict | optional,
    execution | _ExecutionConfigStrict | optional,
    validation | _ValidationConfigStrict | optional,
    state_machine | _RejectStateMachine | optional,
    sinks | _RejectSinks | optional,
    pipeline | Array _NodeStrict,
  },
}

