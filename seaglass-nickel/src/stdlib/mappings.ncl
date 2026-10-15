# Seaglass mapping document helpers.
#
# Import this in your mapping .ncl files to reduce boilerplate:
#   let M = import "mappings.ncl" in ...
#
# Each function produces a FieldMapping record matching the MappingDocument schema.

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
    mapping_with src tgt "Substring" { start = std.to_string start_idx, length = std.to_string len_val },

  split = fun src tgt delim idx =>
    mapping_with src tgt "Split" { delimiter = delim, index = std.to_string idx },

  regex_replace = fun src tgt pat repl =>
    mapping_with src tgt "RegexReplace" { pattern = pat, replacement = repl },

  value_map = fun src tgt mappings_json default_val =>
    mapping_with src tgt "ValueMap" { mappings = mappings_json, "default" = default_val },

  # ── Numeric operations ─────────────────────────────────────────────
  round = fun src tgt places =>
    mapping_with src tgt "Round" { decimal_places = std.to_string places },
  ceil = fun src tgt => mapping src tgt "Ceil",
  floor = fun src tgt => mapping src tgt "Floor",
  abs = fun src tgt => mapping src tgt "Abs",

  # ── DateTime operations ────────────────────────────────────────────
  parse_date = fun src tgt fmt =>
    mapping_with src tgt "ParseDate" { format = fmt },
  format_date = fun src tgt fmt =>
    mapping_with src tgt "FormatDate" { format = fmt },
  add_days = fun src tgt n =>
    mapping_with src tgt "AddDays" { days = std.to_string n },
  extract_year = fun src tgt => mapping src tgt "ExtractYear",
  extract_month = fun src tgt => mapping src tgt "ExtractMonth",
  extract_day = fun src tgt => mapping src tgt "ExtractDay",

  # ── Column / type operations ───────────────────────────────────────
  fill_null = fun src tgt default_val =>
    mapping_with src tgt "FillNull" { "default" = default_val },
  to_string = fun src tgt => mapping src tgt "ToString",
  to_int = fun src tgt => mapping src tgt "ToInt",
  to_float = fun src tgt => mapping src tgt "ToFloat",

  # ── Multi-source ───────────────────────────────────────────────────
  concat = fun sources tgt sep => {
    source_field = sources,
    target_field = tgt,
    transformation_type = "Concatenate",
    params = { separator = sep },
  },
}
