(import "presets/data_cleaning.ncl") & {
  io = {
    input_files = ["input.csv"],
    output_file = "output.csv",
    input_format = "csv",
    output_format = "csv",
  },
}
