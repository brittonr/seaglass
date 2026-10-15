# Seaglass transformation helpers.
#
# Import this in your pipeline .ncl files to reduce boilerplate:
#   let T = import "transforms.ncl" in ...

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
    transform "Substring" col "Substring of %{col}"
    & { params = { start = std.to_string start_idx, length = std.to_string len_val } },

  replace = fun col pat repl =>
    transform "RegexReplace" col "Replace %{pat} in %{col}"
    & { params = { pattern = pat, replacement = repl } },

  split = fun col delim idx =>
    transform "Split" col "Split %{col}"
    & { params = { delimiter = delim, index = std.to_string idx } },

  value_map = fun col mappings_json default_val =>
    transform "ValueMap" col "Map values in %{col}"
    & { params = { mappings = mappings_json, "default" = default_val } },

  # ── Numeric operations ─────────────────────────────────────────────
  round = fun col places =>
    transform "Round" col "Round %{col} to %{std.to_string places} places"
    & { params = { decimal_places = std.to_string places } },

  ceil = fun col => transform "Ceil" col "Ceil %{col}",
  floor = fun col => transform "Floor" col "Floor %{col}",
  abs = fun col => transform "Abs" col "Absolute value of %{col}",

  add = fun col amount =>
    transform "Add" col "Add %{amount} to %{col}"
    & { params = { value = amount } },

  subtract = fun col amount =>
    transform "Subtract" col "Subtract %{amount} from %{col}"
    & { params = { value = amount } },

  multiply = fun col factor =>
    transform "Multiply" col "Multiply %{col} by %{factor}"
    & { params = { value = factor } },

  divide = fun col divisor =>
    transform "Divide" col "Divide %{col} by %{divisor}"
    & { params = { value = divisor } },

  # ── DateTime operations ────────────────────────────────────────────
  parse_date = fun col fmt =>
    transform "ParseDate" col "Parse date in %{col}"
    & { params = { format = fmt } },

  format_date = fun col fmt =>
    transform "FormatDate" col "Format date in %{col}"
    & { params = { format = fmt } },

  add_days = fun col n =>
    transform "AddDays" col "Add %{std.to_string n} days to %{col}"
    & { params = { days = std.to_string n } },

  extract_year = fun col => transform "ExtractYear" col "Extract year from %{col}",
  extract_month = fun col => transform "ExtractMonth" col "Extract month from %{col}",
  extract_day = fun col => transform "ExtractDay" col "Extract day from %{col}",

  # ── Column operations ──────────────────────────────────────────────
  rename_col = fun col new_col_name =>
    transform "RenameColumn" col "Rename %{col} to %{new_col_name}"
    & { params = { new_name = new_col_name } },

  fill_null = fun col fill_val =>
    transform "FillNull" col "Fill nulls in %{col}"
    & { params = { "default" = fill_val } },

  # ── Join ────────────────────────────────────────────────────────────
  join | doc "Join with another data source by matching key columns"
    = fun jt lk rk =>
    transform "Join" "*" "Join (%{jt}) on %{lk}"
    & { params = {
          join_type | String | force = jt,
          left_on | String | force = lk,
          right_on | String | force = rk,
        },
      },

  join_with_suffix | doc "Join with custom suffix for duplicate column names"
    = fun jt lk rk sfx =>
    transform "Join" "*" "Join (%{jt}) on %{lk}"
    & { params = {
          join_type | String | force = jt,
          left_on | String | force = lk,
          right_on | String | force = rk,
          suffix | String | force = sfx,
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
    indexed (std.array.flat_map (fun col => [transform_fn col]) columns),
}
