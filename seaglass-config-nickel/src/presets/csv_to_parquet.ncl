# Pipeline preset: CSV to Parquet conversion.
#
# Generates a pipeline that reads CSV and writes Parquet with type inference.
#
# Usage:
#   (import "presets/csv_to_parquet.ncl") & {
#     src_file = "data.csv",
#     dst_file = "data.parquet",
#   }

{
  # User must supply these via merge
  src_file | not_exported,
  dst_file | not_exported,

  version = "0.1.0",
  metadata = { description = "CSV to Parquet conversion with type inference" },

  io = {
    input_files = [src_file],
    output_file = dst_file,
    input_format = "csv",
    output_format = "parquet",
    delimiter = ",",
    has_header = true,
  },

  execution = {
    enable_type_inference = true,
  },

  pipeline = [{
    id = "convert",
    name = "CSV to Parquet",
    input_source = "original",
  }],
}
