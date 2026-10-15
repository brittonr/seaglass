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

  OutputModeCompatibilityContract = fun label value =>
    if std.is_string value then
      value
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

  OutputModeMappingCompatibilityContract = fun label value =>
    if std.is_string value then
      let valid = ["Replace", "NewColumn", "CustomColumn", "replace", "newcolumn", "customcolumn"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected a supported output mode" label
    else
      std.contract.blame_with_message "expected a string" label,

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
      let valid = ["csv", "excel", "parquet", "json", "arrow", "xml"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: csv, excel, parquet, json, arrow, xml" label
    else
      std.contract.blame_with_message "expected a string" label,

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
  OutputMode = OutputModeCompatibilityContract,
  OutputModeCompatibility = OutputModeCompatibilityContract,
  OutputModeStrict = OutputModeStrictContract,
  OutputModeMappingCompatibility = OutputModeMappingCompatibilityContract,
  OutputModeMappingStrict = OutputModeMappingStrictContract,
  ValidationMode = ValidationModeContract,
  FileFormat = FileFormatContract,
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
