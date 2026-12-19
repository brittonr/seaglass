# Contract for data_constants.ncl config structure.

{
  ColumnNames = {
    id | String,
    name | String,
    "type" | String,
    value | String,
    status | String,
    created_at | String,
    updated_at | String,
    timestamp | String,
    date | String,
    amount | String,
    description | String,
    category | String,
    count | String,
    index | String,
    error | String,
    message | String,
  },

  DataTypes = {
    string | String,
    int | String,
    float | String,
    bool | String,
    date | String,
    datetime | String,
    unknown | String,
  },

  DateFormats = {
    iso | String,
    datetime_iso | String,
    us | String,
    eu | String,
  },

  FileExtensions = {
    csv | String,
    json | String,
    parquet | String,
    excel | String,
    excel_old | String,
    toml | String,
  },

  MimeTypes = {
    csv | String,
    json | String,
    parquet | String,
    excel | String,
    toml | String,
  },

  Defaults = {
    delimiter | String,
    quote_char | String,
    escape_char | String,
    null_value | String,
    true_value | String,
    false_value | String,
  },

  Limits = {
    max_column_name_length | Number,
    max_string_length | Number,
    max_decimal_places | Number,
    dataframe_hash_row_threshold | Number,
    max_cache_string_length | Number,
  },

  SampleData = {
    small_rows | Number,
    large_rows | Number,
    departments | Array String,
    cities | Array String,
  },

  TransformCategories = {
    text | String,
    numeric | String,
    date | String,
    logical | String,
    data | String,
  },

  Patterns = {
    email | String,
    phone_us | String,
    zip_us | String,
    url | String,
    alphanumeric | String,
  },

  DataConstantsConfig = {
    column_names | ColumnNames,
    data_types | DataTypes,
    date_formats | DateFormats,
    file_extensions | FileExtensions,
    mime_types | MimeTypes,
    defaults | Defaults,
    limits | Limits,
    sample_data | SampleData,
    transform_categories | TransformCategories,
    patterns | Patterns,
  },
}