//! Automerge key constants for Pipeline document schema.
//!
//! Keys match the serde field names on Pipeline, Node, Transformation, etc.

// Top-level pipeline keys
pub const VERSION: &str = "version";
pub const METADATA: &str = "metadata";
pub const IO: &str = "io";
pub const EXECUTION: &str = "execution";
pub const VALIDATION: &str = "validation";
pub const PIPELINE: &str = "pipeline";

// Metadata keys
pub const METADATA_NAME: &str = "name";
pub const METADATA_VERSION: &str = "version";
pub const CREATED_AT: &str = "created_at";
pub const DESCRIPTION: &str = "description";
pub const AUTHOR: &str = "author";
pub const TAGS: &str = "tags";

// Node keys
pub const ID: &str = "id";
pub const NAME: &str = "name";
pub const ROLE: &str = "role";
pub const INPUT_SOURCE: &str = "input_source";
pub const INPUT_SOURCE_KIND: &str = "input_source_kind";
pub const JOIN_SOURCE: &str = "join_source";
pub const JOIN_SOURCE_KIND: &str = "join_source_kind";
pub const POSITION: &str = "position";
pub const X: &str = "x";
pub const Y: &str = "y";
pub const TRANSFORMATIONS: &str = "transformations";
pub const VALIDATIONS: &str = "validations";

// Transformation keys
pub const TYPE_NAME: &str = "type";
pub const COLUMN: &str = "column";
pub const ENABLED: &str = "enabled";
pub const PARAMS: &str = "params";
pub const WHERE_CLAUSE: &str = "where_clause";
pub const VALIDATE: &str = "validate";
pub const OUTPUT_MODE: &str = "output_mode";
pub const OUTPUT_MODE_KIND: &str = "output_mode_kind";
pub const INDEX: &str = "index";

// Validation item keys
pub const EXPRESSION: &str = "expression";
pub const SEVERITY: &str = "severity";
pub const ACTIVE: &str = "active";
pub const ERROR_MESSAGE: &str = "error_message";
pub const MODE: &str = "mode";
pub const COLOR: &str = "color";

// TransformationValidation keys
pub const PATTERN: &str = "pattern";
pub const MESSAGE: &str = "message";
pub const CUSTOM: &str = "custom";

// IoConfig keys
pub const INPUT_FILES: &str = "input_files";
pub const OUTPUT_FILE: &str = "output_file";
pub const SOURCE_ENDPOINT: &str = "source_endpoint";
pub const SINK_ENDPOINT: &str = "sink_endpoint";
pub const PROVIDER: &str = "provider";
pub const ENDPOINT: &str = "endpoint";
pub const ENDPOINT_PARAMS: &str = "params";
pub const INPUT_FORMAT: &str = "input_format";
pub const OUTPUT_FORMAT: &str = "output_format";
pub const DELIMITER: &str = "delimiter";
pub const EXCEL_SHEET_NAME: &str = "excel_sheet_name";
pub const HAS_HEADER: &str = "has_header";
pub const PARQUET_OPTIONS: &str = "parquet_options";
pub const COMPRESSION: &str = "compression";
pub const JSON_ROW_POINTER: &str = "json_row_pointer";
pub const JSON_COLUMN_PATHS: &str = "json_column_paths";
pub const XML_ROW_PATH: &str = "xml_row_path";
pub const XML_COLUMN_PATHS: &str = "xml_column_paths";

// ExecutionConfig keys
pub const PARALLEL: &str = "parallel";
pub const BATCH_SIZE_ROWS: &str = "batch_size_rows";
pub const LOG_LEVEL: &str = "log_level";
pub const CACHE_ENABLED: &str = "cache_enabled";
pub const MEMORY_LIMIT_MB: &str = "memory_limit_mb";
pub const TIMEOUT_SECS: &str = "timeout_secs";
pub const VALIDATE_INPUT: &str = "validate_input";
pub const VALIDATE_OUTPUT: &str = "validate_output";
pub const ENABLE_TYPE_INFERENCE: &str = "enable_type_inference";

// ValidationConfig keys
pub const STOP_ON_ERROR: &str = "stop_on_error";
pub const MAX_ERRORS_COUNT: &str = "max_errors_count";
pub const MAX_WARNINGS_COUNT: &str = "max_warnings_count";
pub const VALIDATE_TYPES: &str = "validate_types";
pub const VALIDATE_RANGES: &str = "validate_ranges";
pub const VALIDATE_FORMATS: &str = "validate_formats";
pub const VALIDATE_BUSINESS_RULES: &str = "validate_business_rules";
pub const VALIDATE_REFERENCES: &str = "validate_references";
pub const REJECTED_OUTPUT: &str = "rejected_output";
pub const ON_FAILURE: &str = "on_failure";
