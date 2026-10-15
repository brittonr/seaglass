# Contract for MappingDocument.

let Common = import "common.ncl" in

{
  _NonEmptyString = Common.NonEmpty,
  _NonEmptyArray = Common.NonEmptyArray,
  _FileFormat = Common.FileFormat,
  _OutputModeCompatibility = Common.OutputModeMappingCompatibility,
  _OutputModeStrict = Common.OutputModeMappingStrict,
  _RegexPattern = Common.RegexPattern,

  _ErrorHandling = fun label value =>
    if std.is_string value then
      let valid = ["skip", "warn", "fail", "collect"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: skip, warn, fail, collect" label
    else
      std.contract.blame_with_message "expected a string" label,

  _ValidationRuleType = fun label value =>
    if std.is_string value then
      let valid = ["required", "email", "regex", "range", "unique", "not_null"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected a supported validation rule" label
    else
      std.contract.blame_with_message "expected a string" label,

  _SourceField = fun label value =>
    if std.is_string value then
      value | _NonEmptyString
    else if std.is_array value then
      if std.array.length value > 0 then
        value | Array _NonEmptyString
      else
        std.contract.blame_with_message "expected a non-empty source_field array" label
    else
      std.contract.blame_with_message "expected a non-empty string or non-empty array of strings" label,

  _ParamValueStrict = fun label value =>
    if std.is_string value || std.is_number value || std.is_bool value then
      value
    else
      std.contract.blame_with_message "expected a scalar mapping param value" label,

  MappingMetadata = {
    name | _NonEmptyString,
    version | _NonEmptyString,
    description | String | optional,
    author | String | optional,
    created_at | String | optional,
  },

  MappingMetadataStrict = {
    name | _NonEmptyString,
    version | _NonEmptyString,
    description | String | optional,
    author | String | optional,
    created_at | String | optional,
  },

  EndpointOptionsStrict = {
    delimiter | _NonEmptyString | optional,
    has_header | Bool | optional,
    compression | _NonEmptyString | optional,
    sheet_name | _NonEmptyString | optional,
    encoding | _NonEmptyString | optional,
  },

  DataEndpoint = {
    format | _FileFormat,
    schema | _NonEmptyString | optional,
    options | { .. } | optional,
  },

  DataEndpointStrict = {
    format | _FileFormat,
    schema | _NonEmptyString | optional,
    options | EndpointOptionsStrict | optional,
  },

  MappingParamsStrict = {
    delimiter | _ParamValueStrict | optional,
    index | _ParamValueStrict | optional,
    pattern | _RegexPattern | optional,
    replacement | String | optional,
    default | _ParamValueStrict | optional,
    mappings | _NonEmptyString | optional,
    format | _NonEmptyString | optional,
    separator | String | optional,
    decimals | _ParamValueStrict | optional,
  },

  FieldMapping = {
    source_field | _SourceField,
    target_field | _NonEmptyString,
    transformation_type | _NonEmptyString,
    params | { .. } | optional,
    where_clause | String | optional,
    output_mode | _OutputModeCompatibility | optional,
  },

  FieldMappingStrict = {
    source_field | _SourceField,
    target_field | _NonEmptyString,
    transformation_type | _NonEmptyString,
    params | MappingParamsStrict | optional,
    where_clause | String | optional,
    output_mode | _OutputModeStrict | optional,
  },

  ValidationRule = {
    field | _NonEmptyString,
    rule | _ValidationRuleType,
    message | String | optional,
    pattern | String | optional,
  },

  ValidationRuleStrict = {
    field | _NonEmptyString,
    rule | _ValidationRuleType,
    message | String | optional,
    pattern | _RegexPattern | optional,
  },

  MappingValidation = {
    on_error | _ErrorHandling | optional,
    validation_rules | Array ValidationRule | optional,
  },

  MappingValidationStrict = {
    on_error | _ErrorHandling | optional,
    validation_rules | Array ValidationRuleStrict | optional,
  },

  MappingDocument = {
    metadata | MappingMetadata,
    source | DataEndpoint,
    target | DataEndpoint,
    mappings | Array FieldMapping,
    validation | MappingValidation | optional,
    ..
  },

  MappingStrict = {
    metadata | MappingMetadataStrict,
    source | DataEndpointStrict,
    target | DataEndpointStrict,
    mappings | _NonEmptyArray | Array FieldMappingStrict,
    validation | MappingValidationStrict | optional,
  },
}