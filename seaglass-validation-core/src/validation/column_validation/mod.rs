//! Column validation functionality
//!
//! Functional core: pure column dependency tracking and validation logic.
//! This module is the production owner for validation column dependency analysis;
//! compatibility facades should delegate here instead of reimplementing analyzer loops.

mod dependencies;
mod model;
mod mutations;
mod renaming;

pub use model::{ValidationIssue, ValidationResult};

/// Explicit type-conversion facts.
pub struct TypeConversionRequest<'a> {
    pub column: &'a str,
    pub from_type: &'a str,
    pub to_type: &'a str,
}

/// Explicit column-rename facts.
pub struct ColumnRenameRequest<'a> {
    pub old_name: &'a str,
    pub new_name: &'a str,
}

/// Service for validating column operations
pub struct ColumnValidationService;

impl Default for ColumnValidationService {
    fn default() -> Self {
        Self::new()
    }
}

/// Represents a column dependency found in a transformation or validation
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnDependency {
    /// The node ID where the dependency was found
    pub node_id: String,
    /// The node name for display
    pub node_name: String,
    /// The type of reference (Transformation, Validation, WhereClause)
    pub reference_type: ColumnReferenceType,
    /// Description of how the column is used
    pub description: String,
    /// Index of the transformation or validation (if applicable)
    pub index: Option<u32>,
}

/// Type of column reference
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnReferenceType {
    /// Column is the primary target of a transformation
    TransformationColumn,
    /// Column is referenced in transformation parameters
    TransformationParameter,
    /// Column is referenced in a WHERE clause
    WhereClause,
    /// Column is referenced in a validation expression
    ValidationExpression,
    /// Column is explicitly named in a validation
    ValidationColumn,
}

/// Validation-owned pipeline facts for column dependency policy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PipelineColumnFacts {
    pub nodes: Vec<NodeColumnFacts>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NodeColumnFacts {
    pub id: String,
    pub name: String,
    pub transformations: Vec<TransformationColumnFacts>,
    pub validations: Vec<ValidationColumnFacts>,
    pub output_columns: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TransformationColumnFacts {
    pub enabled: bool,
    pub column: String,
    pub type_name: String,
    pub index: u32,
    pub where_clause: Option<String>,
    pub params: Option<std::collections::HashMap<String, String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationColumnFacts {
    pub enabled: bool,
    pub name: String,
    pub index: u32,
    pub column: Option<String>,
    pub expression: Option<String>,
    pub where_clause: Option<String>,
}
