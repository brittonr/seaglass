//! Column validation functionality
//!
//! Compatibility facade for column validation APIs.
//! Dependency analysis is owned by `seaglass-validation-core`; facade methods
//! delegate to that owner and keep legacy imports stable.

// Tiger Style: Fixed bounds to prevent unbounded memory growth during validation
/// Maximum number of validation issues to collect before truncating
/// Rationale: 1000 issues provides sufficient diagnostic info without exhausting memory
const MAX_VALIDATION_ISSUES: usize = 1_000;
/// Maximum number of errors to collect
const MAX_VALIDATION_ERRORS: usize = 500;
/// Maximum number of warnings to collect
const MAX_VALIDATION_WARNINGS: usize = 500;
/// Maximum expected remove-column errors per requested column.
const MAX_REMOVE_COLUMN_ERRORS_PER_COLUMN_COUNT: usize = 10;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct ValidationIssue {
    pub severity: seaglass_ui_model::Severity,
    pub message: String,
    pub column: Option<String>,
    pub node_id: Option<String>,
    pub affected_columns: Vec<String>,
    pub affected_transformations: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct ValidationResult {
    pub is_valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub affected_nodes: Vec<String>,
    pub issues: Vec<ValidationIssue>,
}

include!("result.rs");

/// Service for validating column operations
pub struct ColumnValidationService;

impl Default for ColumnValidationService {
    fn default() -> Self {
        Self::new()
    }
}

pub use seaglass_validation_core::validation::column_validation::{
    ColumnDependency, ColumnReferenceType,
};

include!("dependencies.rs");
include!("conversion.rs");
include!("queries.rs");
include!("removal.rs");
