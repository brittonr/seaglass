# Shared semantic contracts for Seaglass configuration.
# These helpers document the canonical predicates used by the hand-authored
# config contracts in this directory.

let
  NonEmptyStringContract = fun label value =>
    if std.is_string value then
      if std.string.length (std.string.trim value) > 0 then
        value
      else
        std.contract.blame_with_message "expected a non-empty string" label
    else
      std.contract.blame_with_message "expected a string" label,

  NonEmptyArrayContract = fun label value =>
    if std.is_array value && std.array.length value > 0 then
      value
    else
      std.contract.blame_with_message "expected a non-empty array" label,


  OutputModeStrictContract = fun label value =>
    if std.is_string value then
      let valid = ["replace", "newcolumn"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: replace, newcolumn" label
    else if std.is_record value then
      value | {
        customcolumn | (fun label value =>
          if std.is_string value then
            if std.string.length (std.string.trim value) > 0 then
              value
            else
              std.contract.blame_with_message "expected a non-empty string" label
          else
            std.contract.blame_with_message "expected a string" label),
      }
    else
      std.contract.blame_with_message "expected a string or custom-column record" label,


  OutputModeMappingStrictContract = fun label value =>
    if std.is_string value then
      let valid = ["Replace", "NewColumn", "CustomColumn", "replace", "newcolumn", "customcolumn"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected a supported output mode" label
    else
      std.contract.blame_with_message "expected a string" label,

  ValidationModeContract = fun label value =>
    if std.is_string value then
      let valid = ["strict", "warn", "collect", "skip", "fail"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: strict, warn, collect, skip, fail" label
    else
      std.contract.blame_with_message "expected a string" label,

  FileFormatContract = fun label value =>
    if std.is_string value then
      let valid = ["csv", "excel", "parquet", "json", "xml", "arrow"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: csv, excel, parquet, json, xml, arrow" label
    else
      std.contract.blame_with_message "expected a string" label,

  # Endpoint records are requests, not a place to grant credentials or capabilities.
  # Check keys before applying the record contract (Nickel record contracts are open).
  ProviderEndpointStrictContract = fun label value =>
    if !std.is_record value then
      std.contract.blame_with_message "expected a provider endpoint request record" label
    else if std.array.elem false (std.array.map (fun field =>
      std.array.elem field ["provider", "endpoint", "params"]
    ) (std.record.fields value)) then
      std.contract.blame_with_message "provider endpoint request allows only provider, endpoint, and params" label
    else
      value | {
        provider | (fun label name =>
          if std.is_string name && std.string.is_match "^[A-Za-z0-9][A-Za-z0-9._:-]*$" name then name
          else std.contract.blame_with_message "expected a symbolic provider name" label),
        endpoint | (fun label name =>
          if std.is_string name && std.string.is_match "^[A-Za-z0-9][A-Za-z0-9._:-]*$" name then name
          else std.contract.blame_with_message "expected a symbolic endpoint name" label),
        params | (fun label params =>
          if std.is_record params then
            std.record.map (fun _field param =>
              if std.is_string param
                || std.is_bool param
                || (std.is_number param && std.number.is_integer param)
              then param
              else std.contract.blame_with_message "expected a scalar (string, integer, or boolean) endpoint parameter" label
            ) params
          else std.contract.blame_with_message "expected a record of scalar endpoint parameters" label
        ) | optional,
      },

  # Named multi-source / multi-sink endpoint maps: symbolic alias keys -> strict endpoint requests.
  ProviderEndpointMapStrictContract = fun label value =>
    if !std.is_record value then
      std.contract.blame_with_message "expected a record mapping symbolic aliases to provider endpoint requests" label
    else
      std.record.map (fun alias endpoint =>
        if !(std.is_string alias && std.string.is_match "^[A-Za-z0-9][A-Za-z0-9._-]*$" alias) then
          std.contract.blame_with_message "expected a symbolic endpoint alias name" label
        else if !std.is_record endpoint then
          std.contract.blame_with_message "expected a provider endpoint request record" label
        else if std.array.elem false (std.array.map (fun field =>
          std.array.elem field ["provider", "endpoint", "params"]
        ) (std.record.fields endpoint)) then
          std.contract.blame_with_message "provider endpoint request allows only provider, endpoint, and params" label
        else
          endpoint | {
            provider | (fun label name =>
              if std.is_string name && std.string.is_match "^[A-Za-z0-9][A-Za-z0-9._:-]*$" name then name
              else std.contract.blame_with_message "expected a symbolic provider name" label),
            endpoint | (fun label name =>
              if std.is_string name && std.string.is_match "^[A-Za-z0-9][A-Za-z0-9._:-]*$" name then name
              else std.contract.blame_with_message "expected a symbolic endpoint name" label),
            params | (fun label params =>
              if std.is_record params then
                std.record.map (fun _field param =>
                  if std.is_string param
                    || std.is_bool param
                    || (std.is_number param && std.number.is_integer param)
                  then param
                  else std.contract.blame_with_message "expected a scalar (string, integer, or boolean) endpoint parameter" label
                ) params
              else std.contract.blame_with_message "expected a record of scalar endpoint parameters" label
            ) | optional,
          }
      ) value,

  # Parameters for mid-pipeline ProviderTransform steps: required symbolic provider/endpoint + scalar params.
  ProviderTransformParamsStrictContract = fun label value =>
    if !std.is_record value then
      std.contract.blame_with_message "expected a record of provider transform parameters" label
    else if !(std.record.has_field "provider" value && std.record.has_field "endpoint" value) then
      std.contract.blame_with_message "ProviderTransform params require provider and endpoint" label
    else if !(std.is_string value.provider && std.string.is_match "^[A-Za-z0-9][A-Za-z0-9._:-]*$" value.provider) then
      std.contract.blame_with_message "expected a symbolic provider name" label
    else if !(std.is_string value.endpoint && std.string.is_match "^[A-Za-z0-9][A-Za-z0-9._:-]*$" value.endpoint) then
      std.contract.blame_with_message "expected a symbolic endpoint name" label
    else
      std.record.map (fun _field param =>
        if std.is_string param then
          param
        else if std.is_bool param || (std.is_number param && std.number.is_integer param) then
          std.to_string param
        else
          std.contract.blame_with_message "expected a scalar (string, integer, or boolean) provider transform parameter" label
      ) value,

  StringSelectorsContract = fun label value =>
    if std.is_record value then
      std.record.map (fun _field selector =>
        if std.is_string selector then selector
        else std.contract.blame_with_message "expected a string column selector" label
      ) value
    else std.contract.blame_with_message "expected a record of string column selectors" label,

  NodeRoleStrictContract = fun label value =>
    if std.is_string value && std.array.elem value ["Source", "Transform", "Sink", "Compatibility", "Unknown"] then
      value
    else std.contract.blame_with_message "expected one of: Source, Transform, Sink, Compatibility, Unknown" label,

  InputSourceContract
    | doc "Either 'original', 'file', or a node ID"
    = String,

  ColorHexContract = fun label value =>
    if std.is_string value && std.string.is_match "^#[0-9a-fA-F]{6}$" value then
      value
    else
      std.contract.blame_with_message "expected #RRGGBB color" label,

  RgbTripleContract = fun label value =>
    let pattern = "^(25[0-5]|2[0-4][0-9]|1[0-9]{2}|[1-9]?[0-9]), (25[0-5]|2[0-4][0-9]|1[0-9]{2}|[1-9]?[0-9]), (25[0-5]|2[0-4][0-9]|1[0-9]{2}|[1-9]?[0-9])$" in
    if std.is_string value && std.string.is_match pattern value then
      value
    else
      std.contract.blame_with_message "expected RGB triple like '255, 102, 0' with components between 0 and 255" label,

  CssLengthContract = fun label value =>
    if std.is_string value && std.string.is_match "^[0-9]+(\\.[0-9]+)?(px|rem|em|%|vh|vw)$" value then
      value
    else
      std.contract.blame_with_message "expected CSS length" label,

  CssLengthListContract = fun label value =>
    if std.is_string value && std.string.is_match "^[0-9]+(\\.[0-9]+)?(px|rem|em|%|vh|vw)( [0-9]+(\\.[0-9]+)?(px|rem|em|%|vh|vw))*$" value then
      value
    else
      std.contract.blame_with_message "expected one or more CSS lengths" label,

  RegexPatternContract = fun label value =>
    if std.is_string value then
      let _probe = std.string.is_match value "" in
      value
    else
      std.contract.blame_with_message "expected a regex string" label,

  KeyChordContract = fun label value =>
    if std.is_string value && std.string.is_match "^[ -~]+$" value && std.string.length (std.string.trim value) > 0 then
      value
    else
      std.contract.blame_with_message "expected a keybinding chord" label,

  NonNegativeIntegerContract = fun label value =>
    if std.is_number value && value >= 0 && value == std.number.floor value then
      value
    else
      std.contract.blame_with_message "expected a non-negative integer" label,

  PositiveIntegerContract = fun label value =>
    if std.is_number value && value > 0 && value == std.number.floor value then
      value
    else
      std.contract.blame_with_message "expected a positive integer" label,

  PositiveNumberContract = fun label value =>
    if std.is_number value && value > 0 then
      value
    else
      std.contract.blame_with_message "expected a positive number" label,

  UrlLikeContract = fun label value =>
    if std.is_string value && std.string.is_match "^https?://[^\\s]+$" value then
      value
    else
      std.contract.blame_with_message "expected http(s) URL" label,

  SemverContract = fun label value =>
    if std.is_string value && std.string.is_match "^[0-9]+\\.[0-9]+\\.[0-9]+$" value then
      value
    else
      std.contract.blame_with_message "expected semantic version x.y.z" label,

  Rfc3339LikeContract = fun label value =>
    if std.is_string value && std.string.is_match "^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]+)?(Z|[+-][0-9]{2}:[0-9]{2})$" value then
      value
    else
      std.contract.blame_with_message "expected RFC3339-like timestamp" label,

  ProfileNameContract = fun label value =>
    if std.is_string value && std.string.is_match "^[A-Za-z0-9][A-Za-z0-9._-]*$" value then
      value
    else
      std.contract.blame_with_message "expected profile name using letters, numbers, dots, underscores, or hyphens" label
in

{
  OutputModeStrict = OutputModeStrictContract,
  OutputModeMappingStrict = OutputModeMappingStrictContract,
  ValidationMode = ValidationModeContract,
  FileFormat = FileFormatContract,
  ProviderEndpointStrict = ProviderEndpointStrictContract,
  ProviderEndpointMapStrict = ProviderEndpointMapStrictContract,
  ProviderTransformParamsStrict = ProviderTransformParamsStrictContract,
  StringSelectors = StringSelectorsContract,
  NodeRoleStrict = NodeRoleStrictContract,
  InputSource = InputSourceContract,
  NonEmpty = NonEmptyStringContract,
  NonEmptyArray = NonEmptyArrayContract,
  ColorHex = ColorHexContract,
  RgbTriple = RgbTripleContract,
  CssLength = CssLengthContract,
  CssLengthList = CssLengthListContract,
  RegexPattern = RegexPatternContract,
  KeyChord = KeyChordContract,
  NonNegativeInteger = NonNegativeIntegerContract,
  PositiveInteger = PositiveIntegerContract,
  PositiveMegabytes = PositiveIntegerContract,
  PositiveBytes = PositiveIntegerContract,
  PositiveMilliseconds = PositiveIntegerContract,
  PositiveTimeoutSeconds = PositiveIntegerContract,
  PositiveNumber = PositiveNumberContract,
  UrlLike = UrlLikeContract,
  Semver = SemverContract,
  Rfc3339Like = Rfc3339LikeContract,
  ProfileName = ProfileNameContract,
}
