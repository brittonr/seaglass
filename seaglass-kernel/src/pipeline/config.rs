#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputMode {
    #[default]
    Replace,
    NewColumn,
    CustomColumn(alloc::string::String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValidationMode {
    Strict,
    #[default]
    Warn,
    Collect,
    Skip,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct TransformationValidation {
    #[serde(default = "default_none_string")]
    pub pattern: Option<alloc::string::String>,
    #[serde(default = "default_none_string")]
    pub message: Option<alloc::string::String>,
    #[serde(default = "default_none_string")]
    pub custom: Option<alloc::string::String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct TransformationSpec {
    #[serde(rename = "type")]
    pub type_name: alloc::string::String,
    pub column: alloc::string::String,
    pub description: alloc::string::String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_none_params")]
    pub params: Option<alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>>,
    #[serde(default = "default_none_string")]
    pub where_clause: Option<alloc::string::String>,
    #[serde(default = "default_none_validation")]
    pub validate: Option<TransformationValidation>,
    #[serde(default)]
    pub output_mode: OutputMode,
    pub order: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct ValidationSpec {
    pub name: alloc::string::String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<alloc::string::String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression: Option<alloc::string::String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<alloc::string::String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<alloc::string::String>,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub where_clause: Option<alloc::string::String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub error_message: alloc::string::String,
    #[serde(default)]
    pub mode: ValidationMode,
    pub order: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<alloc::string::String>,
    #[serde(
        default = "default_string_list",
        skip_serializing_if = "alloc::vec::Vec::is_empty"
    )]
    pub tags: alloc::vec::Vec<alloc::string::String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Metadata {
    #[serde(default = "default_empty_string")]
    pub created_at: alloc::string::String,
    #[serde(default = "default_description")]
    pub description: alloc::string::String,
    #[serde(default = "default_author")]
    pub author: alloc::string::String,
    #[serde(default = "default_string_list")]
    pub tags: alloc::vec::Vec<alloc::string::String>,
}

impl Default for Metadata {
    fn default() -> Self {
        Self {
            created_at: default_empty_string(),
            description: default_description(),
            author: default_author(),
            tags: default_string_list(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IoConfig {
    #[serde(default = "default_string_list")]
    pub input_files: alloc::vec::Vec<alloc::string::String>,
    #[serde(default = "default_none_string")]
    pub output_file: Option<alloc::string::String>,
    #[serde(default = "default_input_format")]
    pub input_format: alloc::string::String,
    #[serde(default = "default_input_format")]
    pub output_format: alloc::string::String,
    #[serde(default = "default_delimiter")]
    pub delimiter: alloc::string::String,
    #[serde(default = "default_none_string")]
    pub excel_sheet_name: Option<alloc::string::String>,
    #[serde(default = "default_true")]
    pub has_header: bool,
}

impl Default for IoConfig {
    fn default() -> Self {
        Self {
            input_files: default_string_list(),
            output_file: default_none_string(),
            input_format: default_input_format(),
            output_format: default_input_format(),
            delimiter: default_delimiter(),
            excel_sheet_name: default_none_string(),
            has_header: default_true(),
        }
    }
}

// Serialized pipeline execution config keeps independent feature toggles stable.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ExecutionConfig {
    #[serde(default)]
    pub parallel: bool,
    #[serde(default = "default_batch_size_rows")]
    pub batch_size_rows: u32,
    #[serde(default = "default_log_level")]
    pub log_level: alloc::string::String,
    #[serde(default)]
    pub materialized_results_enabled: bool,
    #[serde(default = "default_memory_limit_mb")]
    pub memory_limit_mb: u32,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u32,
    #[serde(default = "default_true")]
    pub validate_input: bool,
    #[serde(default = "default_true")]
    pub validate_output: bool,
    #[serde(default)]
    pub enable_type_inference: bool,
}

impl Default for ExecutionConfig {
    fn default() -> Self {
        Self {
            parallel: false,
            batch_size_rows: default_batch_size_rows(),
            log_level: default_log_level(),
            materialized_results_enabled: false,
            memory_limit_mb: default_memory_limit_mb(),
            timeout_secs: default_timeout_secs(),
            validate_input: default_true(),
            validate_output: default_true(),
            enable_type_inference: false,
        }
    }
}

// Serialized validation config keeps independent rule toggles stable.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ValidationConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub stop_on_error: bool,
    #[serde(default = "default_max_errors_count")]
    pub max_errors_count: u32,
    #[serde(default = "default_max_warnings_count")]
    pub max_warnings_count: u32,
    #[serde(default = "default_true")]
    pub validate_types: bool,
    #[serde(default = "default_true")]
    pub validate_ranges: bool,
    #[serde(default = "default_true")]
    pub validate_formats: bool,
    #[serde(default = "default_true")]
    pub validate_business_rules: bool,
    #[serde(default = "default_true")]
    pub validate_references: bool,
}

impl Default for ValidationConfig {
    fn default() -> Self {
        Self {
            enabled: default_true(),
            stop_on_error: false,
            max_errors_count: default_max_errors_count(),
            max_warnings_count: default_max_warnings_count(),
            validate_types: default_true(),
            validate_ranges: default_true(),
            validate_formats: default_true(),
            validate_business_rules: default_true(),
            validate_references: default_true(),
        }
    }
}
