# Contract for the Transformation type.
# Field names match serde output (note: `type` not `type_name`).
#
# Per-type param contracts validate required parameters at config time.
# The generic Transformation contract accepts any params; per-type
# contracts are applied by stdlib helpers (transforms.ncl).

let Common = import "common.ncl" in

{
  Transformation = {
    "type" | String,
    column | String,
    description | String | optional,
    enabled | Bool | optional,
    params | { .. } | optional,
    where_clause | String | optional,
    validate | { .. } | optional,
    output_mode | Common.OutputModeCompatibility | optional,
    index | Number,
  },

  # Per-type param contracts for stdlib helpers.
  ComputedColumnParams = {
    expression | Common.NonEmpty,
    output_column | Common.NonEmpty,
  },
}
