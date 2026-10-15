# Contract for regex_patterns.ncl config structure.

{
  _NonEmptyString = fun label value =>
    if std.is_string value && std.string.length (std.string.trim value) > 0 then
      value
    else
      std.contract.blame_with_message "expected a non-empty string" label,

  _RegexPatternString = fun label value =>
    if std.is_string value then
      let _probe = std.string.is_match value "" in
      value
    else
      std.contract.blame_with_message "expected a regex string" label,

  RegexPattern = {
    name | _NonEmptyString,
    pattern | _RegexPatternString,
    description | _NonEmptyString,
    category | _NonEmptyString,
  },

  RegexBlock = {
    name | _NonEmptyString,
    pattern | _RegexPatternString,
    description | _NonEmptyString,
  },

  RegexPatternsConfig = {
    common_patterns | Array RegexPattern,
    building_blocks | Array RegexBlock,
  },
}
