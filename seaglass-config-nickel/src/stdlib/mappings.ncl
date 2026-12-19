# Seaglass mapping document helpers.
#
# Import this in your mapping .ncl files to reduce boilerplate:
#   let M = import "mappings.ncl" in ...
#
# Each function produces a FieldMapping record matching the MappingDocument schema.

let signed_integer = fun label value =>
  if std.is_number value && value == std.number.truncate value then value
  else std.contract.blame_with_message "expected an integer" label
in
let nonnegative_integer = fun label value =>
  if std.is_number value && value >= 0 && value == std.number.floor value then value
  else std.contract.blame_with_message "expected a non-negative integer" label
in

{
  # ── Base helper ────────────────────────────────────────────────────
  mapping = fun src tgt typ => {
    source_field = src,
    target_field = tgt,
    transformation_type = typ,
  },

  mapping_with = fun src tgt typ prms => {
    source_field = src,
    target_field = tgt,
    transformation_type = typ,
    params = prms,
  },

  # ── String operations ──────────────────────────────────────────────
  rename = fun src tgt => mapping_with src tgt "RenameColumn" { new_name = tgt },
  lower = fun src tgt => mapping src tgt "LowerCase",
  upper = fun src tgt => mapping src tgt "UpperCase",
  trim = fun src tgt => mapping src tgt "Trim",
  length = fun src tgt => mapping src tgt "Length",
  capitalize = fun src tgt => mapping src tgt "Capitalize",
  normalize_ws = fun src tgt => mapping src tgt "NormalizeWhitespace",
  remove_non_alnum = fun src tgt => mapping src tgt "RemoveNonAlphanumeric",

  substring = fun src tgt start_idx len_val =>
    let checked_start | signed_integer = start_idx in
    let checked_length | nonnegative_integer = len_val in
    mapping_with src tgt "Substring" {
      start = std.to_string checked_start,
      length = std.to_string checked_length,
    },

  split = fun src tgt delim idx =>
    let checked_index | nonnegative_integer = idx in
    mapping_with src tgt "Split" { delimiter = delim, index = checked_index },

  regex_replace = fun src tgt pat repl =>
    mapping_with src tgt "RegexReplace" { pattern = pat, replacement = repl },

  # Author ValueMap as a string-to-string Nickel record.
  value_map = fun src tgt mappings default_val =>
    let checked | { _ : String } = mappings in
    mapping_with src tgt "ValueMap" { mappings = std.serialize 'Json checked, "default" = default_val },

  # ── Numeric operations ─────────────────────────────────────────────
  round = fun src tgt places =>
    let checked_places | (fun label value =>
      if std.is_number value && value >= 0 && value <= 10 && value == std.number.floor value then
        value
      else
        std.contract.blame_with_message "expected decimal places between 0 and 10 as an integer" label
    ) = places in
    mapping_with src tgt "Round" { decimals = checked_places },
  ceil = fun src tgt => mapping src tgt "Ceil",
  floor = fun src tgt => mapping src tgt "Floor",
  abs = fun src tgt => mapping src tgt "Abs",

  # ── DateTime operations ────────────────────────────────────────────
  parse_date = fun src tgt fmt =>
    mapping_with src tgt "ParseDate" { format = fmt },
  format_date = fun src tgt fmt =>
    mapping_with src tgt "FormatDate" { format = fmt },
  add_days = fun src tgt n =>
    let checked_days | signed_integer = n in
    mapping_with src tgt "AddDays" { days = std.to_string checked_days },
  extract_year = fun src tgt => mapping src tgt "ExtractYear",
  extract_month = fun src tgt => mapping src tgt "ExtractMonth",
  extract_day = fun src tgt => mapping src tgt "ExtractDay",

  # ── Column / type operations ───────────────────────────────────────
  fill_null = fun src tgt default_val =>
    let checked_value | String = default_val in
    mapping_with src tgt "FillNull" { value = checked_value },
  to_string = fun src tgt => mapping src tgt "ToString",
  to_int = fun src tgt => mapping src tgt "ToInt",
  to_float = fun src tgt => mapping src tgt "ToFloat",

  # ── Multi-source ───────────────────────────────────────────────────
  concat = fun sources tgt sep =>
    let checked_sources | (fun label value =>
      if std.is_array value && std.array.length value >= 2 then value
      else std.contract.blame_with_message "Concatenate requires at least two source columns" label
    ) = sources in
    {
      source_field = checked_sources,
      target_field = tgt,
      transformation_type = "Concatenate",
      params = { separator = sep },
    },
}
