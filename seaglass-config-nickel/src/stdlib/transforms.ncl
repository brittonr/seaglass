# Seaglass transformation helpers.
#
# Import this in your pipeline .ncl files to reduce boilerplate:
#   let T = import "transforms.ncl" in ...

let string_array_json = fun values =>
  let checked | Array String = values in
  std.serialize 'Json checked
in

let signed_integer = fun label value =>
  if std.is_number value && value == std.number.truncate value then value
  else std.contract.blame_with_message "expected an integer" label
in
let nonnegative_integer = fun label value =>
  if std.is_number value && value >= 0 && value == std.number.floor value then value
  else std.contract.blame_with_message "expected a non-negative integer" label
in

{
  # Build a transformation record from type, column, and description.
  # `index` is default 0 so `indexed` can override it via merge.
  transform = fun typ col desc => {
    "type" = typ,
    column = col,
    description = desc,
    enabled = true,
    index | default = 0,
  },

  # ── String operations ──────────────────────────────────────────────
  upper = fun col => transform "UpperCase" col "Convert %{col} to uppercase",
  lower = fun col => transform "LowerCase" col "Convert %{col} to lowercase",
  trim  = fun col => transform "Trim" col "Trim whitespace from %{col}",
  length = fun col => transform "Length" col "Length of %{col}",
  capitalize = fun col => transform "Capitalize" col "Capitalize %{col}",
  normalize_ws = fun col => transform "NormalizeWhitespace" col "Normalize whitespace in %{col}",
  remove_non_alnum = fun col => transform "RemoveNonAlphanumeric" col "Remove non-alphanumeric from %{col}",

  substring = fun col start_idx len_val =>
    let checked_start | signed_integer = start_idx in
    let checked_length | nonnegative_integer = len_val in
    transform "Substring" col "Substring of %{col}"
    & { params = { start = std.to_string checked_start, length = std.to_string checked_length } },

  # Literal substring replacement; regex matching is a distinct helper.
  replace = fun col from_text to_text =>
    transform "Replace" col "Replace %{from_text} in %{col}"
    & { params = { from = from_text, to = to_text } },

  regex_replace = fun col pat repl =>
    transform "RegexReplace" col "Replace %{pat} in %{col}"
    & { params = { pattern = pat, replacement = repl } },

  # Concatenate into a named column; the source columns remain unchanged.
  concatenate = fun source other sep target =>
    transform "Concatenate" source "Concatenate %{source} and %{other}"
    & { params = {
          other_column | String | force = other,
          separator | String | force = sep,
        },
        output_mode = { customcolumn | String | force = target },
      },

  split = fun col delim idx =>
    let checked_index | nonnegative_integer = idx in
    transform "Split" col "Split %{col}"
    & { params = { delimiter = delim, index = std.to_string checked_index } },

  # Padding widths and capture-group indices are numeric Nickel values;
  # the executor expects their decimal string representations.
  pad_left = fun col width fill =>
    let checked_width | nonnegative_integer = width in
    let checked_fill | String = fill in
    transform "PadLeft" col "Pad %{col} on the left"
    & { params = { length = std.to_string checked_width, fill_char = checked_fill } },

  pad_right = fun col width fill =>
    let checked_width | nonnegative_integer = width in
    let checked_fill | String = fill in
    transform "PadRight" col "Pad %{col} on the right"
    & { params = { length = std.to_string checked_width, fill_char = checked_fill } },

  regex_extract = fun col pat group_idx =>
    let checked_pattern | String = pat in
    let checked_group | nonnegative_integer = group_idx in
    transform "RegexExtract" col "Extract %{checked_pattern} from %{col}"
    & { params = { pattern = checked_pattern, group = std.to_string checked_group } },

  # ── Numeric operations ─────────────────────────────────────────────
  round = fun col places =>
    let round_places | (fun label value =>
      if std.is_number value && value >= 0 && value <= 10 && value == std.number.floor value then
        value
      else
        std.contract.blame_with_message "expected decimal places between 0 and 10 as an integer" label
    ) = places in
    transform "Round" col "Round %{col} to %{std.to_string round_places} places"
    & { params = { decimals = std.to_string round_places } },

  ceil = fun col => transform "Ceil" col "Ceil %{col}",
  floor = fun col => transform "Floor" col "Floor %{col}",
  abs = fun col => transform "Abs" col "Absolute value of %{col}",

  add = fun col amount =>
    let checked_amount | Number = amount in
    transform "Add" col "Add %{checked_amount} to %{col}"
    & { params = { value = std.to_string checked_amount } },

  subtract = fun col amount =>
    let checked_amount | Number = amount in
    transform "Subtract" col "Subtract %{checked_amount} from %{col}"
    & { params = { value = std.to_string checked_amount } },

  multiply = fun col factor =>
    let checked_factor | Number = factor in
    transform "Multiply" col "Multiply %{col} by %{checked_factor}"
    & { params = { value = std.to_string checked_factor } },

  divide = fun col divisor =>
    let checked_divisor | Number = divisor in
    transform "Divide" col "Divide %{col} by %{checked_divisor}"
    & { params = { value = std.to_string checked_divisor } },

  # ── DateTime operations ────────────────────────────────────────────
  parse_date = fun col fmt =>
    transform "ParseDate" col "Parse date in %{col}"
    & { params = { format = fmt } },

  format_date = fun col fmt =>
    transform "FormatDate" col "Format date in %{col}"
    & { params = { format = fmt } },

  add_days = fun col n =>
    let checked_days | signed_integer = n in
    transform "AddDays" col "Add %{std.to_string checked_days} days to %{col}"
    & { params = { days = std.to_string checked_days } },

  extract_year = fun col => transform "ExtractYear" col "Extract year from %{col}",
  extract_month = fun col => transform "ExtractMonth" col "Extract month from %{col}",
  extract_day = fun col => transform "ExtractDay" col "Extract day from %{col}",

  # ── Column operations ──────────────────────────────────────────────
  rename_col = fun col new_col_name =>
    transform "RenameColumn" col "Rename %{col} to %{new_col_name}"
    & { params = { new_name = new_col_name } },

  fill_null = fun col fill_val =>
    transform "FillNull" col "Fill nulls in %{col}"
    & { params = { value = fill_val } },

  # ── Join ────────────────────────────────────────────────────────────
  # Join key arrays are serialized into the runtime's JSON-string parameters.
  join | doc "Join with another data source by matching key columns"
    = fun jt left_columns right_columns =>
    let lk = string_array_json left_columns in
    let rk = string_array_json right_columns in
    transform "Join" "*" "Join (%{jt}) on %{lk}"
    & { params = {
          join_type | String | force = jt,
          left_on | String | force = lk,
          right_on | String | force = rk,
        },
      },

  join_with_suffix | doc "Join with custom suffix for duplicate column names"
    = fun jt left_columns right_columns sfx =>
    let lk = string_array_json left_columns in
    let rk = string_array_json right_columns in
    transform "Join" "*" "Join (%{jt}) on %{lk}"
    & { params = {
          join_type | String | force = jt,
          left_on | String | force = lk,
          right_on | String | force = rk,
          suffix | String | force = sfx,
        },
      },

  # Array order determines the resulting aggregation column order.
  aggregate = fun groups specs =>
    let checked | Array { column: String, function: String, alias: String } = specs in
    transform "Aggregate" "_row" "Aggregate rows"
    & { params = {
          group_by = string_array_json groups,
          aggregations = std.serialize 'Json checked,
        },
      },

  deduplicate = fun column_names keep_policy =>
    transform "Deduplicate" "_row" "Deduplicate rows"
    & { params = {
          columns = string_array_json column_names,
          keep | String | force = keep_policy,
        },
      },
  # Sort keys retain their order and individual directions; null placement is shared.
  sort = fun specs nulls_last =>
    let checked | Array { column: String, descending: Bool } = specs in
    let checked_nulls_last | Bool = nulls_last in
    transform "Sort" "_row" "Sort rows"
    & { params = {
          columns = std.serialize 'Json checked,
          nulls_last = std.to_string checked_nulls_last,
        },
      },


  # ── Predicate-based row operations ─────────────────────────────────
  filter | doc "Keep rows matching a SQL predicate"
    = fun condition_str =>
    transform "Filter" "_row" "Filter rows by %{condition_str}"
    & { where_clause | String | force = condition_str },

  # SQL reads the entire input DataFrame; no source column is selected.
  sql_query | doc "Run a SQL query against the input table"
    = fun sql =>
    let checked_sql | String = sql in
    transform "SqlQuery" "_row" "Execute SQL query"
    & { params = { query = checked_sql } },

  # Mid-pipeline provider transform invokes an authorized table-in -> table-out endpoint.
  provider_transform | doc "Invoke a host-authorized mid-pipeline provider transform endpoint"
    = fun provider_name endpoint_name extra_params =>
    let checked_provider | String = provider_name in
    let checked_endpoint | String = endpoint_name in
    let checked_params | { .. } = extra_params in
    transform "ProviderTransform" "_row" "Invoke provider transform %{checked_provider}/%{checked_endpoint}"
    & { params = checked_params & {
          provider | String | force = checked_provider,
          endpoint | String | force = checked_endpoint,
        },
      },

  conditional_replace | doc "Choose literal strings using a SQL predicate"
    = fun col condition_str if_true_value if_false_value =>
    transform "ConditionalReplace" col "Conditionally replace %{col}"
    & { params = {
          condition | String | force = condition_str,
          if_true | String | force = if_true_value,
          if_false | String | force = if_false_value,
        },
      },

  # ── ConditionalSplit ──────────────────────────────────────────
  conditional_split | doc "Split rows into matched/unmatched branches"
    = fun condition_str =>
    transform "ConditionalSplit" "*" "Split on %{condition_str}"
    & { params = { where_clause | String | force = condition_str } },

  # ── Computed columns ────────────────────────────────────────────────
  computed_column | doc "Create a new column from a SQL-like expression"
    = fun expr output_col =>
    transform "ComputedColumn" output_col "Computed: %{expr}"
    & { params = {
          expression | String | force = expr,
          output_column | String | force = output_col,
        },
      },

  # ── Type conversion ────────────────────────────────────────────────
  to_string = fun col => transform "ToString" col "Convert %{col} to string",
  to_int = fun col => transform "ToInt" col "Convert %{col} to integer",
  to_float = fun col => transform "ToFloat" col "Convert %{col} to float",

  # ── Combinators ────────────────────────────────────────────────────

  # Auto-assign sequential index values to a list of transformations.
  indexed = fun transforms =>
    std.array.map_with_index (fun i t =>
      std.record.insert "index" i (std.record.remove "index" t)
    ) transforms,

  # Clean text: trim then uppercase. Returns an indexed list.
  clean_text = fun col => indexed [
    trim col,
    upper col,
  ],

  # Apply the same transformation function to multiple columns.
  # Returns a flat indexed list.
  to_columns = fun transform_fn columns =>
    indexed (std.array.map transform_fn columns),
}
