//! Validation rule export/import system
//!
//! Functional core: pure serialization/deserialization for validation rule exchange.

pub mod export_service;
pub mod format_converters;
pub mod import_service;
pub(crate) mod markdown_escape;
pub mod preserves;
pub mod validation_rule_export_service;

// Re-export main types and services
pub use export_service::ValidationRuleExportService as ExportService;
pub use format_converters::*;
pub use import_service::ValidationRuleImportService as ImportService;
pub use preserves::{
    decode_validation_rule_export_preserves, encode_validation_rule_export_preserves,
    validate_validation_rule_export,
};
pub use validation_rule_export_service::ValidationRuleExportService;

// Re-export common types for convenience
use chrono::{DateTime, Utc};
use seaglass_validation_core::advanced::{AdvancedValidationRule, RuleCategory};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ValidationRuleExportError {
    #[error("Preserves interchange error: {0}")]
    Preserves(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Deserialization error: {0}")]
    Deserialization(String),

    #[error("File operation error: {0}")]
    FileOperation(String),

    #[error("Format not supported: {0}")]
    UnsupportedFormat(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Version compatibility error: {0}")]
    VersionCompatibility(String),
}

/// Export format options
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Json,
    Yaml,
    Markdown,
    Nickel,
}

impl ExportFormat {
    pub fn from_extension(ext: &str) -> Result<Self, ValidationRuleExportError> {
        match ext.to_lowercase().as_str() {
            "json" => Ok(ExportFormat::Json),
            "yaml" | "yml" => Ok(ExportFormat::Yaml),
            "md" | "markdown" => Ok(ExportFormat::Markdown),
            "ncl" => Ok(ExportFormat::Nickel),
            _ => Err(ValidationRuleExportError::UnsupportedFormat(format!(
                "Unsupported file extension: {ext}"
            ))),
        }
    }

    pub fn to_extension(&self) -> &'static str {
        match self {
            ExportFormat::Json => "json",
            ExportFormat::Yaml => "yaml",
            ExportFormat::Markdown => "md",
            ExportFormat::Nickel => "ncl",
        }
    }

    pub fn content_type(&self) -> &'static str {
        match self {
            ExportFormat::Json => "application/json",
            ExportFormat::Yaml => "application/yaml",
            ExportFormat::Markdown => "text/markdown",
            ExportFormat::Nickel => "application/x-nickel",
        }
    }
}

/// Container for exported validation rules with metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationRuleExport {
    /// Export metadata
    pub metadata: ExportMetadata,

    /// The validation rules
    pub rules: Vec<AdvancedValidationRule>,

    /// Optional rule collections/categories
    pub collections: BTreeMap<String, Vec<String>>, // collection_name -> rule_ids

    /// Dependencies between rules
    pub dependencies: BTreeMap<String, Vec<String>>, // rule_id -> dependent_rule_ids
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportMetadata {
    /// Export format version for compatibility
    pub version: String,

    /// Timestamp when export was created
    pub created_at: DateTime<Utc>,

    /// Application version that created this export
    pub seaglass_version: String,

    /// Optional description of the export
    pub description: Option<String>,

    /// Tags for categorization
    pub tags: Vec<String>,

    /// Source pipeline/project name
    pub source: Option<String>,

    /// Author information
    pub author: Option<String>,

    /// Total number of rules in export
    pub rule_count: usize,

    /// Rule types summary
    pub rule_types: BTreeMap<String, usize>,

    /// Checksum for integrity verification
    pub checksum: Option<String>,
}

/// Options for rule export
#[derive(Debug, Clone, PartialEq)]
pub struct ExportOptions {
    pub format: ExportFormat,
    pub include_metadata: bool,
    pub include_dependencies: bool,
    pub include_collections: bool,
    pub pretty_print: bool,
    pub compress: bool,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub author: Option<String>,
    /// Source pipeline or project name for tracking origin
    pub source: Option<String>,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            format: ExportFormat::Nickel,
            include_metadata: true,
            include_dependencies: true,
            include_collections: true,
            pretty_print: true,
            compress: false,
            description: None,
            tags: Vec::new(),
            author: None,
            source: None,
        }
    }
}

/// Options for rule import
#[derive(Debug, Clone, PartialEq)]
pub struct ImportOptions {
    pub merge_strategy: MergeStrategy,
    pub validate_compatibility: bool,
    pub skip_invalid: bool,
    pub preserve_ids: bool,
    pub update_existing: bool,
    pub create_backup: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeStrategy {
    Replace,    // Replace all existing rules
    Merge,      // Merge with existing rules
    AddOnly,    // Only add new rules, skip existing
    UpdateOnly, // Only update existing rules
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            merge_strategy: MergeStrategy::Merge,
            validate_compatibility: true,
            skip_invalid: false,
            preserve_ids: true,
            update_existing: true,
            create_backup: true,
        }
    }
}

/// Result of import operation
#[derive(Debug, Clone, PartialEq)]
pub struct ImportResult {
    pub success: bool,
    pub imported_count: usize,
    pub updated_count: usize,
    pub skipped_count: usize,
    pub failed_count: usize,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub backup_path: Option<String>,
}

/// Preview information for export operation
#[derive(Debug, Clone, PartialEq)]
pub struct ExportPreview {
    pub rule_count: usize,
    pub rule_types: HashMap<RuleCategory, usize>,
    pub estimated_size_bytes: usize,
    pub format: ExportFormat,
    pub includes_metadata: bool,
    pub includes_dependencies: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum ImportAction {
    Added,
    Updated,
    Skipped,
}
