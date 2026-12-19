# Contract for MappingDocument.

let Common = import "common.ncl" in

{
  _NonEmptyString = Common.NonEmpty,
  _NonEmptyArray = Common.NonEmptyArray,
  _FileFormat = fun label value =>
    if std.is_string value && std.array.elem value ["csv", "json", "parquet", "xml"] then value
    else std.contract.blame_with_message "expected one of: csv, json, parquet, xml" label,
  _OutputModeStrict = Common.OutputModeMappingStrict,
  _RegexPattern = Common.RegexPattern,

  _ErrorHandling = fun label value =>
    if std.is_string value then
      let valid = ["skip", "fail", "default"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: skip, fail, default" label
    else
      std.contract.blame_with_message "expected a string" label,

  _ValidationRuleType = fun label value =>
    if std.is_string value then
      let valid = ["not_null", "regex", "range", "length"] in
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
    if std.is_string value || std.is_bool value || std.is_number value then value
    else std.contract.blame_with_message "expected a scalar mapping param value" label,

  _UnsignedLength = fun label value =>
    if std.is_number value && value >= 0 && value <= 4294967295
       && value == std.number.floor value then value
    else std.contract.blame_with_message "expected an unsigned 32-bit integer" label,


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


  DataEndpointStrict = {
    format | _FileFormat,
    schema | _NonEmptyString | optional,
    options | EndpointOptionsStrict | optional,
  },

  MappingParamsStrict = {
    new_name | _NonEmptyString | optional,
    delimiter | _ParamValueStrict | optional,
    index | _ParamValueStrict | optional,
    start | _ParamValueStrict | optional,
    length | _ParamValueStrict | optional,
    pattern | _RegexPattern | optional,
    replacement | String | optional,
    default | _ParamValueStrict | optional,
    value | String | optional,
    mappings | _NonEmptyString | optional,
    format | _NonEmptyString | optional,
    separator | String | optional,
    decimals | _ParamValueStrict | optional,
    days | _ParamValueStrict | optional,
  },


  FieldMappingStrict = fun label value =>
    let checked | {
      source_field | _SourceField,
      target_field | _NonEmptyString,
      transformation_type | _NonEmptyString,
      params | MappingParamsStrict | optional,
      where_clause | String | optional,
      output_mode | _OutputModeStrict | optional,
    } = value in
    if checked.transformation_type == "Concatenate"
       && std.is_array checked.source_field
       && std.array.length checked.source_field < 2 then
      std.contract.blame_with_message "Concatenate requires at least two source columns" label
    else checked,


  ValidationRuleStrict = fun label value =>
    let checked | {
      field | _NonEmptyString,
      rule | _ValidationRuleType,
      message | String | optional,
      pattern | _RegexPattern | optional,
      min | Number | optional,
      max | Number | optional,
      min_length | _UnsignedLength | optional,
      max_length | _UnsignedLength | optional,
      default_value | _ParamValueStrict | optional,
    } = value in
    if checked.rule == "regex"
       && !std.record.has_field "pattern" checked then
      std.contract.blame_with_message "regex rule requires pattern" label
    else if checked.rule == "range"
       && !std.record.has_field "min" checked
       && !std.record.has_field "max" checked then
      std.contract.blame_with_message "range rule requires min or max" label
    else if checked.rule == "range"
       && std.record.has_field "min" checked
       && std.record.has_field "max" checked
       && checked.min > checked.max then
      std.contract.blame_with_message "range min must not exceed max" label
    else if checked.rule == "length"
       && !std.record.has_field "min_length" checked
       && !std.record.has_field "max_length" checked then
      std.contract.blame_with_message "length rule requires min_length or max_length" label
    else if checked.rule == "length"
       && std.record.has_field "min_length" checked
       && std.record.has_field "max_length" checked
       && checked.min_length > checked.max_length then
      std.contract.blame_with_message "length min_length must not exceed max_length" label
    else checked,


  MappingValidationStrict = fun label value =>
    let checked | {
      on_error | _ErrorHandling | optional,
      validation_rules | Array ValidationRuleStrict | optional,
    } = value in
    if std.record.has_field "on_error" checked
       && checked.on_error == "default"
       && std.record.has_field "validation_rules" checked
       && std.array.elem false (std.array.map (fun rule =>
         std.record.has_field "default_value" rule
       ) checked.validation_rules) then
      std.contract.blame_with_message "default on_error requires default_value on every rule" label
    else checked,


  MappingStrict = {
    metadata | MappingMetadataStrict,
    source | DataEndpointStrict,
    target | DataEndpointStrict,
    mappings | _NonEmptyArray | Array FieldMappingStrict,
    validation | MappingValidationStrict | optional,
  },
}