# Source-of-truth data constants including column names, data types, and validation
# This file defines consistent naming, typing, and data processing constants
# throughout data operations. Generates Rust constants via codegen.

{
  column_names = {
    id = "id", name = "name", type = "type", value = "value", status = "status",
    created_at = "created_at", updated_at = "updated_at", timestamp = "timestamp",
    date = "date", amount = "amount", description = "description", category = "category",
    count = "count", index = "index", error = "error", message = "message",
  },
  data_types = { string = "String", int = "Int", float = "Float", bool = "Boolean", date = "Date", datetime = "DateTime", unknown = "Unknown" },
  date_formats = { iso = "%Y-%m-%d", datetime_iso = "%Y-%m-%d %H:%M:%S", us = "%m/%d/%Y", eu = "%d/%m/%Y" },
  file_extensions = { csv = "csv", json = "json", parquet = "parquet", excel = "xlsx", excel_old = "xls", toml = "toml" },
  mime_types = { csv = "text/csv", json = "application/json", parquet = "application/octet-stream", excel = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", toml = "application/toml" },
  defaults = { delimiter = ",", quote_char = "\"", escape_char = "\\", null_value = "", true_value = "true", false_value = "false" },
  limits = { max_column_name_length = 255, max_string_length = 65536, max_decimal_places = 10, dataframe_hash_row_threshold = 1000, max_cache_string_length = 64 },
  sample_data = {
    small_rows = 5, large_rows = 50,
    departments = ["Engineering", "Sales", "Marketing", "HR", "Finance"],
    cities = ["New York", "San Francisco", "Chicago", "Austin", "Seattle"],
  },
  transform_categories = { text = "text", numeric = "numeric", date = "date", logical = "logical", data = "data" },
  patterns = {
    email = "^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\\.[a-zA-Z]{2,}$",
    phone_us = "^\\(?([0-9]{3})\\)?[-. ]?([0-9]{3})[-. ]?([0-9]{4})$",
    zip_us = "^\\d{5}(-\\d{4})?$",
    url = "^https?://[^\\s/$.?#].[^\\s]*$",
    alphanumeric = "^[a-zA-Z0-9]+$",
  },
}