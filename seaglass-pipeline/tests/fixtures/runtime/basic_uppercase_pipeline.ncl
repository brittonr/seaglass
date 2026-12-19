{
  version = "0.1.0",
  metadata = {
    author = "runtime matrix fixture",
    created_at = "2026-04-25T00:00:00Z",
    description = "Basic uppercase runtime fixture pipeline",
  },
  io = {
    delimiter = ",",
    has_header = true,
    input_files = ["runtime/data/basic_input.csv"],
    input_format = "csv",
    output_file = "runtime/expected/basic_output.csv",
    output_format = "csv",
  },
  pipeline = [
    {
      id = "uppercase_name",
      input_source = "original",
      name = "Uppercase name",
      transformations = [
        {
          column = "name",
          description = "Convert name to uppercase",
          enabled = true,
          index = 0,
          type = "UpperCase",
        },
      ],
    },
  ],
}
