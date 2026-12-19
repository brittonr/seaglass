# Seaglass validation helpers (`let V = import "validations.ncl" in ...`).
#
# 1. Mapping validation rules — ValidationRule records for MappingDocument.
# 2. Pipeline validation helpers — Validation records for node `validations`
#    arrays (SQL predicates; custom rules accept caller-authored SQL).
#    Pair with `V.with_indices [ ... ]` for explicit sequential ordering.

# SQL fragments shared by pipeline validation builders. Existing simple
# identifiers remain unquoted to preserve authored expression identity.
let sql_field = fun fld =>
  if std.string.is_match "^[A-Za-z_][A-Za-z0-9_]*$" fld
     && !std.array.elem (std.string.uppercase fld) [
       "ALL", "AND", "AS", "BETWEEN", "BY", "CASE", "CAST", "CROSS", "ELSE", "END", "EXISTS",
       "FALSE", "FROM", "FULL", "GROUP", "HAVING", "IN", "INNER", "IS", "JOIN", "LEFT", "LIKE",
       "MATCHES", "NOT", "NULL", "ON", "OR", "ORDER", "OUTER", "RIGHT", "SELECT", "SIMILAR",
       "THEN", "TO", "TRUE", "UNION", "WHEN", "WHERE",
     ]
  then fld
  else "\"%{std.string.replace "\"" "\"\"" fld}\""
in
let sql_string = fun value => "'%{std.string.replace "'" "''" value}'" in

# Only authored metadata is merged into a custom rule; absent fields remain absent.
let RuleDetails = {
  mode | String,
  description | String,
  column | String | optional,
  tags | Array String | optional,
  color | String | optional,
  severity | String | optional,
  enabled | Bool | optional,
  active | Bool | optional,
  index | Number | optional,
} in

let LengthBound = fun label value =>
  if std.is_number value && value >= 0 && value <= 4294967295
     && value == std.number.floor value then value
  else std.contract.blame_with_message "expected an unsigned 32-bit character count" label
in
let RangeBound = fun label value =>
  if std.is_number value then value
  else std.contract.blame_with_message "expected a number; write a date or text range with V.rule" label
in
let ordered_upper = fun lower => fun label upper =>
  if upper >= lower then upper
  else std.contract.blame_with_message "minimum must not exceed maximum" label
in

let exposed_sql_field = sql_field in
{
  sql_field = exposed_sql_field,

  # ---------------------------------------------------------------------------
  # Pipeline validation helpers
  #
  # Each produces a Validation record with a SQL WHERE expression.
  # The pipeline executor evaluates the expression; rows where it returns
  # false are flagged as violations.
  #
  # not_null, matches, one_of, and the length checks compare the field's text
  # form (CAST(field AS STRING)), so they also work on numeric columns.
  # ---------------------------------------------------------------------------

  # Field must not be null and not empty string.
  not_null = fun fld msg => {
    name = "not_null_%{fld}",
    expression = "%{sql_field fld} IS NOT NULL AND CAST(%{sql_field fld} AS STRING) != ''",
    error_message = msg,
    mode | default = "collect",
    severity | default = "error",
    column = fld,
    enabled | default = true,
    active | default = true,
    tags | default = ["data-quality", "not-null"],
    index | default = 0,
  },

  # Non-null field values must be unique across the input table.
  # Pair this helper with not_null when null values are invalid.
  unique = fun fld msg =>
    let maximum_value_count = 1 in
    {
      name = "unique_%{fld}",
      expression = "COUNT(%{sql_field fld}) GROUP BY %{sql_field fld} <= %{std.to_string maximum_value_count}",
      error_message = msg,
      mode | default = "collect",
      severity | default = "error",
      column = fld,
      enabled | default = true,
      active | default = true,
      tags | default = ["data-quality", "unique"],
      index | default = 0,
    },

  # Field value must match a regex pattern.
  # Uses MATCHES which normalizes to SIMILAR TO in the SQL engine.
  matches = fun fld pat msg => {
    name = "matches_%{fld}",
    expression = "CAST(%{sql_field fld} AS STRING) MATCHES %{sql_string pat}",
    error_message = msg,
    mode | default = "collect",
    severity | default = "error",
    column = fld,
    enabled | default = true,
    active | default = true,
    tags | default = ["data-quality", "format"],
    index | default = 0,
  },

  # Field value must be within a numeric range [min, max] inclusive.
  in_range = fun fld mn mx msg =>
    let checked_min | RangeBound = mn in
    let checked_max | RangeBound = mx in
    let ordered_max | (ordered_upper checked_min) = checked_max in
    {
      name = "range_%{fld}",
      expression = "%{sql_field fld} BETWEEN %{std.to_string checked_min} AND %{std.to_string ordered_max}",
      error_message = msg,
      mode | default = "collect",
      severity | default = "error",
      column = fld,
      enabled | default = true,
      active | default = true,
      tags | default = ["data-quality", "range"],
      index | default = 0,
    },

  # Field value must be one of the allowed values.
  one_of = fun fld vals msg =>
    let quoted = std.array.map sql_string vals in
    let list = std.string.join ", " quoted in
    {
      name = "one_of_%{fld}",
      expression = "CAST(%{sql_field fld} AS STRING) IN (%{list})",
      error_message = msg,
      mode | default = "collect",
      severity | default = "error",
      column = fld,
      enabled | default = true,
      active | default = true,
      tags | default = ["data-quality", "allowed-values"],
      index | default = 0,
    },

  # Field value must be parseable as the given type (integer, float, string,
  # date, datetime, boolean). A value that does not parse is flagged, never an
  # execution failure: date, datetime, and boolean use IS_DATE, IS_DATETIME, and
  # IS_BOOLEAN, which read a value the way ToDate (%Y-%m-%d), ToDateTime
  # (%Y-%m-%d %H:%M:%S), and ToBoolean read it by default. A strict CAST would
  # fail the whole rule on the first bad value.
  is_type = fun fld ty msg =>
    let kind = std.string.lowercase ty in
    {
      name = "type_%{fld}",
      expression =
        if kind == "date" then "IS_DATE(%{sql_field fld})"
        else if kind == "datetime" || kind == "timestamp" then "IS_DATETIME(%{sql_field fld})"
        else if kind == "boolean" || kind == "bool" then "IS_BOOLEAN(%{sql_field fld})"
        else "CAST(%{sql_field fld} AS %{std.string.uppercase ty}) IS NOT NULL",
      error_message = msg,
      mode | default = "collect",
      severity | default = "warning",
      column = fld,
      enabled | default = true,
      active | default = true,
      tags | default = ["data-quality", "type-check"],
      index | default = 0,
    },

  # String field must have at least n characters.
  min_length = fun fld n msg =>
    let count | LengthBound = n in
    {
      name = "min_length_%{fld}",
      expression = "LENGTH(CAST(%{sql_field fld} AS STRING)) >= %{std.to_string count}",
      error_message = msg,
      mode | default = "collect",
      severity | default = "error",
      column = fld,
      enabled | default = true,
      active | default = true,
      tags | default = ["data-quality", "length"],
      index | default = 0,
    },

  # String field must have at most n characters.
  max_length = fun fld n msg =>
    let count | LengthBound = n in
    {
      name = "max_length_%{fld}",
      expression = "LENGTH(CAST(%{sql_field fld} AS STRING)) <= %{std.to_string count}",
      error_message = msg,
      mode | default = "collect",
      severity | default = "error",
      column = fld,
      enabled | default = true,
      active | default = true,
      tags | default = ["data-quality", "length"],
      index | default = 0,
    },

  # String field length must be within [min, max] inclusive.
  length_between = fun fld mn mx msg =>
    let checked_min | LengthBound = mn in
    let checked_max | LengthBound = mx in
    let ordered_max | (ordered_upper checked_min) = checked_max in
    {
      name = "length_%{fld}",
      expression = "LENGTH(CAST(%{sql_field fld} AS STRING)) BETWEEN %{std.to_string checked_min} AND %{std.to_string ordered_max}",
      error_message = msg,
      mode | default = "collect",
      severity | default = "error",
      column = fld,
      enabled | default = true,
      active | default = true,
      tags | default = ["data-quality", "length"],
      index | default = 0,
    },

  # Custom SQL expression: true means valid. The caller supplies the exact
  # rule name and required mode/description; optional metadata is not inferred.
  rule = fun rule_name expr msg authored_details =>
    let checked_details | RuleDetails = authored_details in
    {
      name = rule_name,
      expression = expr,
      error_message = msg,
    } & checked_details,

  # Assign sequential indices to rules, replacing any authored index.
  # Use this when a node's validations need explicit sequential ordering.
  with_indices = fun validations =>
    std.array.map_with_index (fun idx rule =>
      let without_index =
        if std.record.has_field "index" rule
        then std.record.remove "index" rule
        else rule in
      std.record.insert "index" idx without_index
    ) validations,

  # ---------------------------------------------------------------------------
  # MappingDocument validation rules (distinct schema, not pipeline aliases)
  #
  # These produce ValidationRule records for MappingDocument, whose `field`,
  # `rule`, and `message` fields differ from pipeline Validation records.
  # ---------------------------------------------------------------------------

  # Mapping field must not be null (empty strings are allowed).
  mapping_not_null = fun fld msg => {
    field = fld,
    rule = "not_null",
    message = msg,
  },

  # Mapping field must match a regex pattern.
  mapping_regex = fun fld pat msg => {
    field = fld,
    rule = "regex",
    pattern = pat,
    message = msg,
  },

  # Mapping field value must be within inclusive numeric bounds.
  mapping_range = fun fld min_val max_val msg =>
    let checked_min | Number = min_val in
    let checked_max | Number = max_val in
    let ordered_max | (ordered_upper checked_min) = checked_max in
    {
      field = fld,
      rule = "range",
      min = checked_min,
      max = ordered_max,
      message = msg,
    },

  # Mapping field length is measured in UTF-8 characters, inclusive.
  mapping_length = fun fld min_length max_length msg =>
    let checked_min | LengthBound = min_length in
    let checked_max | LengthBound = max_length in
    let ordered_max | (ordered_upper checked_min) = checked_max in
    {
      field = fld,
      rule = "length",
      min_length = checked_min,
      max_length = ordered_max,
      message = msg,
    },
}
