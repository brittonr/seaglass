/// Data-related constants including column names, data types, and validation
///
/// These constants ensure consistent naming and typing throughout
/// data processing operations.
// Common column names
pub const COL_ID: &str = "id";
pub const COL_NAME: &str = "name";
pub const COL_TYPE: &str = "type";
pub const COL_VALUE: &str = "value";
pub const COL_STATUS: &str = "status";
pub const COL_CREATED_AT: &str = "created_at";
pub const COL_UPDATED_AT: &str = "updated_at";
pub const COL_TIMESTAMP: &str = "timestamp";
pub const COL_DATE: &str = "date";
pub const COL_AMOUNT: &str = "amount";
pub const COL_DESCRIPTION: &str = "description";
pub const COL_CATEGORY: &str = "category";
pub const COL_COUNT: &str = "count";
pub const COL_INDEX: &str = "index";
pub const COL_ERROR: &str = "error";
pub const COL_MESSAGE: &str = "message";

// Data type strings
pub const TYPE_STRING: &str = "String";
pub const TYPE_INT: &str = "Int";
pub const TYPE_FLOAT: &str = "Float";
pub const TYPE_BOOL: &str = "Boolean";
pub const TYPE_DATE: &str = "Date";
pub const TYPE_DATETIME: &str = "DateTime";
pub const TYPE_UNKNOWN: &str = "Unknown";

// Common data formats
pub const DATE_FORMAT_ISO: &str = "%Y-%m-%d";
pub const DATETIME_FORMAT_ISO: &str = "%Y-%m-%d %H:%M:%S";
pub const DATE_FORMAT_US: &str = "%m/%d/%Y";
pub const DATE_FORMAT_EU: &str = "%d/%m/%Y";

// File extensions
pub const EXT_CSV: &str = "csv";
pub const EXT_JSON: &str = "json";
pub const EXT_PARQUET: &str = "parquet";
pub const EXT_EXCEL: &str = "xlsx";
pub const EXT_EXCEL_OLD: &str = "xls";
pub const EXT_TOML: &str = "toml";

// MIME types
pub const MIME_CSV: &str = "text/csv";
pub const MIME_JSON: &str = "application/json";
pub const MIME_PARQUET: &str = "application/octet-stream";
pub const MIME_EXCEL: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
pub const MIME_TOML: &str = "application/toml";

// Default values
pub const DEFAULT_DELIMITER: &str = ",";
pub const DEFAULT_QUOTE_CHAR: char = '"';
pub const DEFAULT_ESCAPE_CHAR: char = '\\';
pub const DEFAULT_NULL_VALUE: &str = "";
pub const DEFAULT_TRUE_VALUE: &str = "true";
pub const DEFAULT_FALSE_VALUE: &str = "false";

// Validation constants
pub const MAX_COLUMN_NAME_LENGTH: usize = 255;
pub const MAX_STRING_LENGTH: usize = 65536;
pub const MAX_DECIMAL_PLACES: usize = 10;

// DataFrame processing constants
/// Maximum rows to hash for DataFrame uniqueness check.
/// For larger DataFrames, only schema and row count are hashed for performance.
pub const DATAFRAME_HASH_ROW_THRESHOLD: usize = 1000;

/// Maximum string length to cache for repeated value formatting.
/// Strings longer than this are not cached to avoid excessive memory usage.
pub const MAX_CACHE_STRING_LENGTH: usize = 64;

// Sample data constants
pub const SAMPLE_DATA_SMALL_ROWS: usize = 5;
pub const SAMPLE_DATA_LARGE_ROWS: usize = 50;
pub const SAMPLE_DATA_DEPARTMENTS: &[&str] =
    &["Engineering", "Sales", "Marketing", "HR", "Finance"];
pub const SAMPLE_DATA_CITIES: &[&str] =
    &["New York", "San Francisco", "Chicago", "Austin", "Seattle"];

// Transformation categories
pub const TRANSFORM_CATEGORY_TEXT: &str = "text";
pub const TRANSFORM_CATEGORY_NUMERIC: &str = "numeric";
pub const TRANSFORM_CATEGORY_DATE: &str = "date";
pub const TRANSFORM_CATEGORY_LOGICAL: &str = "logical";
pub const TRANSFORM_CATEGORY_DATA: &str = "data";

// Common patterns
pub const PATTERN_EMAIL: &str = r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$";
pub const PATTERN_PHONE_US: &str = r"^\(?([0-9]{3})\)?[-. ]?([0-9]{3})[-. ]?([0-9]{4})$";
pub const PATTERN_ZIP_US: &str = r"^\d{5}(-\d{4})?$";
pub const PATTERN_URL: &str = r"^https?://[^\s/$.?#].[^\s]*$";
pub const PATTERN_ALPHANUMERIC: &str = r"^[a-zA-Z0-9]+$";
