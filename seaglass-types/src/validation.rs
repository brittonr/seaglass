//! Validation types for pipeline transformation output validation.

use serde::{Deserialize, Serialize};

/// Validation mode for a node.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ValidationMode {
    /// Strict validation — stop on first error
    Strict,
    /// Warn on errors but continue processing
    #[default]
    Warn,
    /// Collect all errors and warnings
    Collect,
    /// Skip validation entirely
    Skip,
    /// Fail validation — stop processing on error
    Fail,
}

/// Transformation output validation definition.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct TransformationValidation {
    /// Regex pattern for validation
    #[serde(default = "default_none_string")]
    pub pattern: Option<String>,

    /// Error message for validation failures
    #[serde(default = "default_none_string")]
    pub message: Option<String>,

    /// Custom validation expression
    #[serde(default = "default_none_string")]
    pub custom: Option<String>,
}

/// Explicit serde default for Option<String>
fn default_none_string() -> Option<String> {
    None
}
