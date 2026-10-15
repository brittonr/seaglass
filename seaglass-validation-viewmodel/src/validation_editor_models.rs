//! Validation rule models and types

use seaglass_types::pipeline::Validation;
use seaglass_types::validation::ValidationMode;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors that can occur during validation rule operations
#[derive(Error, Debug)]
pub enum ValidationEditorError {
    #[error("Failed to parse validation rules from text")]
    ParseError,

    #[error("Unsupported format - expected JSON or legacy JSON array")]
    UnsupportedFormat,

    #[error("Invalid JSON format: {message}")]
    InvalidJsonFormat { message: String },

    #[error("Legacy JSON format error: {message}")]
    LegacyJsonError { message: String },
}

/// Validation rule structure for the UI
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ValidationRule {
    pub id: String,
    pub column: String,
    pub condition: String,
    pub error_message: String,
    pub rule_type: ValidationRuleDef,
}

impl Default for ValidationRule {
    fn default() -> Self {
        Self {
            id: String::new(),
            column: String::new(),
            condition: String::new(),
            error_message: String::new(),
            rule_type: ValidationRuleDef::Required,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ValidationRuleDef {
    Range { min: Option<f64>, max: Option<f64> },
    Pattern { regex: String },
    Required,
    Unique,
    Custom { expression: String },
}

/// Result of importing validation rules, including metadata about the import
#[derive(Debug)]
pub struct ImportResult {
    pub rules: Vec<ValidationRule>,
    pub format: &'static str,
    pub count: usize,
}

/// Export format for validation rules
#[derive(Serialize, Deserialize)]
pub struct ValidationRulesExport {
    pub version: String,
    pub exported_at: String,
    pub node_name: Option<String>,
    pub rules: Vec<ValidationRule>,
}

/// Parse existing validation rules from node validation
pub fn parse_validation_rules(validations: &[Validation]) -> Vec<ValidationRule> {
    validations
        .iter()
        .enumerate()
        .map(|(i, validation)| ValidationRule {
            id: format!("rule_{i}"),
            column: validation.column.clone().unwrap_or_default(),
            condition: validation.expression.clone().unwrap_or_default(),
            error_message: validation.description.clone().unwrap_or_default(),
            rule_type: ValidationRuleDef::Custom {
                expression: validation.expression.clone().unwrap_or_default(),
            },
        })
        .collect()
}

/// Convert validation rules to Validation objects
pub fn validation_rules_to_validations(rules: Vec<ValidationRule>) -> Vec<Validation> {
    rules
        .into_iter()
        .map(|rule| Validation {
            name: rule.id.clone(),
            description: Some(rule.error_message.clone()),
            expression: Some(rule.condition.clone()),
            column: Some(rule.column.clone()),
            severity: Some("error".to_string()),
            active: true,
            where_clause: None,
            enabled: true,
            error_message: rule.error_message.clone(),
            mode: ValidationMode::Warn,
            index: 0,
            color: None,
            tags: Vec::new(),
        })
        .collect()
}

/// Format rule type for display
pub fn format_rule_type(rule_type: &ValidationRuleDef) -> String {
    match rule_type {
        ValidationRuleDef::Range { min, max } => match (min, max) {
            (Some(min), Some(max)) => format!("Range: {min} - {max}"),
            (Some(min), None) => format!("Min: {min}"),
            (None, Some(max)) => format!("Max: {max}"),
            (None, None) => "Range".to_string(),
        },
        ValidationRuleDef::Pattern { regex } => format!("Pattern: {regex}"),
        ValidationRuleDef::Required => "Required".to_string(),
        ValidationRuleDef::Unique => "Unique".to_string(),
        ValidationRuleDef::Custom { expression } => format!("Custom: {expression}"),
    }
}

/// Import validation rules from JSON
///
/// Returns an `ImportResult` containing the parsed rules and metadata about the
/// format detected. Caller is responsible for logging import details and for
/// performing any Nickel evaluation before calling this function.
pub fn import_validation_rules(text: &str) -> Result<ImportResult, ValidationEditorError> {
    // Try to parse as JSON (structured export format)
    match serde_json::from_str::<ValidationRulesExport>(text) {
        Ok(export) => {
            let count = export.rules.len();
            Ok(ImportResult {
                rules: export.rules,
                format: "JSON",
                count,
            })
        }
        Err(json_error) => {
            // Try to parse as just an array of rules for legacy JSON compatibility
            match serde_json::from_str::<Vec<ValidationRule>>(text) {
                Ok(rules) => {
                    let count = rules.len();
                    Ok(ImportResult {
                        rules,
                        format: "Legacy JSON",
                        count,
                    })
                }
                Err(legacy_error) => {
                    // Both JSON formats failed, return the most relevant error
                    if text.trim().starts_with('[') {
                        Err(ValidationEditorError::LegacyJsonError {
                            message: legacy_error.to_string(),
                        })
                    } else {
                        Err(ValidationEditorError::InvalidJsonFormat {
                            message: json_error.to_string(),
                        })
                    }
                }
            }
        }
    }
}
