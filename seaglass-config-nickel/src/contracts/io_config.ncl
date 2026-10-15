# Contract for IoConfig.
# File format fields validated against ParsedFileFormat enum values.

let
  FileFormat = fun label value =>
    if std.is_string value then
      let valid = ["csv", "excel", "parquet", "json", "arrow", "xml"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: csv, excel, parquet, json, arrow, xml" label
    else
      std.contract.blame_with_message "expected a string" label,
in

{
  IoConfig = {
    input_files | Array String | optional,
    output_file | String | optional,
    input_format | FileFormat | optional,
    output_format | FileFormat | optional,
    delimiter | String | optional,
    excel_sheet_name | String | optional,
    has_header | Bool | optional,
  },
}
