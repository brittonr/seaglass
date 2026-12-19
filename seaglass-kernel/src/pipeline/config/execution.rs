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
    #[serde(default, alias = "materialized_results_enabled")]
    pub cache_enabled: bool,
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
            cache_enabled: false,
            memory_limit_mb: default_memory_limit_mb(),
            timeout_secs: default_timeout_secs(),
            validate_input: default_true(),
            validate_output: default_true(),
            enable_type_inference: false,
        }
    }
}

/// What the executor does with rows that fail enabled validation rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationFailureMode {
    #[default]
    Keep,
    Split,
}

impl ValidationConfig {
    /// A category toggle the executor cannot honor, as the first one switched off.
    ///
    /// A node rule carries its own category, so `false` would silently not apply; both
    /// pipeline validation and the executor refuse it instead.
    pub fn unsupported_category_toggle(&self) -> Option<&'static str> {
        [
            ("validate_types", self.validate_types),
            ("validate_ranges", self.validate_ranges),
            ("validate_formats", self.validate_formats),
            ("validate_business_rules", self.validate_business_rules),
            ("validate_references", self.validate_references),
        ]
        .into_iter()
        .find_map(|(field, value)| (!value).then_some(field))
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
    #[serde(
        default = "default_none_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub rejected_output: Option<alloc::string::String>,
    #[serde(default)]
    pub on_failure: ValidationFailureMode,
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
            rejected_output: None,
            on_failure: ValidationFailureMode::Keep,
        }
    }
}
