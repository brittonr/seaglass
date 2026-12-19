# Pipeline preset: data cleaning.
#
# Generates a pipeline that trims, normalizes whitespace, and uppercases
# each specified column, plus a not_null validation per column.
#
# Usage:
#   (import "presets/data_cleaning.ncl") & {
#     columns = ["name", "email", "address"],
#     io = { input_files = ["raw.csv"], output_file = "clean.csv",
#            input_format = "csv", output_format = "csv" },
#   }

let T = import "transforms.ncl" in
let V = import "validations.ncl" in

{
  # User must supply these via merge
  columns | not_exported,

  # Optional IO config — defaults to CSV and stays exported in the generated pipeline.
  io | default = {
    input_files = ["input.csv"],
    output_file = "output.csv",
    input_format = "csv",
    output_format = "csv",
  },

  version = "0.1.0",
  metadata = { description = "Data cleaning pipeline — trim, normalize, uppercase" },

  pipeline = [{
    id = "clean",
    name = "Data Cleaning",
    input_source = "original",
    transformations = T.indexed (
      std.array.flat_map (fun col => [
        T.trim col,
        T.normalize_ws col,
        T.upper col,
      ]) columns
    ),
    validations = V.with_indices (
      std.array.map (fun col =>
        V.not_null col "%{col} is required"
      ) columns
    ),
  }],
}
