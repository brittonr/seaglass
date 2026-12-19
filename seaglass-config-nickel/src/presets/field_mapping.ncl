# Pipeline preset: field mapping (rename columns).
#
# Generates a pipeline with RenameColumn transforms from a mapping spec.
#
# Usage:
#   (import "presets/field_mapping.ncl") & {
#     mappings = [
#       { from = "fname", to = "first_name" },
#       { from = "lname", to = "last_name" },
#     ],
#   }

let T = import "transforms.ncl" in

{
  # User must supply these via merge
  mappings | not_exported,

  # Optional IO config that stays exported in the generated pipeline.
  io | default = {
    input_files = ["input.csv"],
    output_file = "output.csv",
    input_format = "csv",
    output_format = "csv",
  },

  version = "0.1.0",
  metadata = { description = "Field mapping pipeline — rename columns" },

  pipeline = [{
    id = "map_fields",
    name = "Field Mapping",
    input_source = "original",
    transformations = T.indexed (
      std.array.map (fun m =>
        T.rename_col m.from m.to
      ) mappings
    ),
  }],
}
