# Contract for IoConfig.
# File format fields validated against ParsedFileFormat enum values.

let Common = import "common.ncl" in

let
  FileFormat = fun label value =>
    if std.is_string value then
      let valid = ["csv", "excel", "parquet", "json", "xml", "arrow"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected one of: csv, excel, parquet, json, xml, arrow" label
    else
      std.contract.blame_with_message "expected a string" label,
in

{
  IoConfig = {
    input_files | Array String | optional,
    output_file | String | optional,
    source_endpoint | Common.ProviderEndpointStrict | optional,
    sink_endpoint | Common.ProviderEndpointStrict | optional,
    source_endpoints | Common.ProviderEndpointMapStrict | optional,
    sink_endpoints | Common.ProviderEndpointMapStrict | optional,
    input_format | FileFormat | optional,
    output_format | FileFormat | optional,
    delimiter | String | optional,
    excel_sheet_name | String | optional,
    has_header | Bool | optional,
    json_row_pointer | String | optional,
    json_column_paths | Common.StringSelectors | optional,
    xml_row_path | String | optional,
    xml_column_paths | Common.StringSelectors | optional,
  },
}
