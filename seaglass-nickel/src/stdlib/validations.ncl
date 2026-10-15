# Seaglass validation helpers.
#
# Import this in your pipeline .ncl files to reduce boilerplate:
#   let V = import "validations.ncl" in ...
#
# Two categories of helpers:
#
# 1. Mapping validation rules (legacy) — produce ValidationRule records
#    for the MappingDocument schema. Used with mapping configs.
#
# 2. Pipeline validation helpers (new) — produce full Validation records
#    for pipeline node `validations` arrays. Each generates a SQL WHERE
#    expression that the executor evaluates against every row.
#
# Pipeline usage:
#   validations = V.with_indices [
#     V.not_null "email" "Email is required",
#     V.unique "customer_id" "Customer IDs must be unique",
#     V.matches "email" "^.+@.+$" "Invalid email",
#     V.in_range "age" 0 150 "Age out of range",
#     V.one_of "status" ["active", "inactive"] "Bad status",
#   ],

{
  # ---------------------------------------------------------------------------
  # Pipeline validation helpers
  #
  # Each produces a Validation record with a SQL WHERE expression.
  # The pipeline executor evaluates the expression; rows where it returns
  # false are flagged as violations.
  # ---------------------------------------------------------------------------

  # Field must not be null and not empty string.
  not_null = fun fld msg => {
    name = "not_null_%{fld}",
    expression = "%{fld} IS NOT NULL AND %{fld} != ''",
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
      expression = "COUNT(%{fld}) GROUP BY %{fld} <= %{std.to_string maximum_value_count}",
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
    expression = "%{fld} MATCHES '%{pat}'",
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
  in_range = fun fld mn mx msg => {
    name = "range_%{fld}",
    expression = "%{fld} BETWEEN %{std.to_string mn} AND %{std.to_string mx}",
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
    let quoted = std.array.map (fun v => "'%{v}'") vals in
    let list = std.string.join ", " quoted in
    {
      name = "one_of_%{fld}",
      expression = "%{fld} IN (%{list})",
      error_message = msg,
      mode | default = "collect",
      severity | default = "error",
      column = fld,
      enabled | default = true,
      active | default = true,
      tags | default = ["data-quality", "allowed-values"],
      index | default = 0,
    },

  # Field value must be parseable as the given type (integer, float, etc.).
  is_type = fun fld ty msg => {
    name = "type_%{fld}",
    expression = "CAST(%{fld} AS %{std.string.uppercase ty}) IS NOT NULL",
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
  min_length = fun fld n msg => {
    name = "min_length_%{fld}",
    expression = "LENGTH(%{fld}) >= %{std.to_string n}",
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
  max_length = fun fld n msg => {
    name = "max_length_%{fld}",
    expression = "LENGTH(%{fld}) <= %{std.to_string n}",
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
  length_between = fun fld mn mx msg => {
    name = "length_%{fld}",
    expression = "LENGTH(%{fld}) BETWEEN %{std.to_string mn} AND %{std.to_string mx}",
    error_message = msg,
    mode | default = "collect",
    severity | default = "error",
    column = fld,
    enabled | default = true,
    active | default = true,
    tags | default = ["data-quality", "length"],
    index | default = 0,
  },

  # Custom SQL expression as a validation rule.
  # The expression must return true for valid rows.
  check = fun fld expr msg => {
    name = "check_%{fld}",
    expression = expr,
    error_message = msg,
    mode | default = "collect",
    severity | default = "error",
    column = fld,
    enabled | default = true,
    active | default = true,
    tags | default = ["data-quality", "custom"],
    index | default = 0,
  },

  # Auto-assign sequential indices to an array of validation records.
  # Use this to wrap the validations array so each rule gets a unique index.
  with_indices = fun validations =>
    std.array.generate
      (fun idx => std.array.at idx validations & { index = idx })
      (std.array.length validations),

  # ---------------------------------------------------------------------------
  # Mapping validation rules (legacy)
  #
  # These produce ValidationRule records for the MappingDocument schema.
  # Kept for backward compatibility with mapping configs.
  # ---------------------------------------------------------------------------

  # Legacy: field must not be null/empty (mapping schema).
  mapping_not_null = fun fld msg => {
    field = fld,
    rule = "not_null",
    message = msg,
  },

  # Legacy: field must match a regex pattern (mapping schema).
  mapping_regex = fun fld pat msg => {
    field = fld,
    rule = "regex",
    pattern = pat,
    message = msg,
  },

  # Legacy: field value must be within a numeric range (mapping schema).
  mapping_range = fun fld min_val max_val msg => {
    field = fld,
    rule = "range",
    pattern = "%{std.to_string min_val}..%{std.to_string max_val}",
    message = msg,
  },

  # Legacy: field values must be unique (mapping schema).
  mapping_unique = fun fld msg => {
    field = fld,
    rule = "unique",
    message = msg,
  },

  # Legacy: custom validation expression (mapping schema).
  mapping_custom = fun fld expr msg => {
    field = fld,
    rule = "custom",
    pattern = expr,
    message = msg,
  },
}
