//! Validation error types and structures for pipeline validation.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use thiserror::Error;

/// Hash an error in report order, but treat aggregate lookup maps as unordered.
pub(crate) fn hash_error_record<H: Hasher>(error: &ValidationErrorRecord, state: &mut H) {
    match error {
        ValidationErrorRecord::RowLevel {
            node_id,
            node_name,
            column,
            row,
            original_row,
            value,
            condition,
            message,
            color,
            tags,
        } => {
            0u8.hash(state);
            (
                node_id, node_name, column, row, original_row, value, condition, message, color,
                tags,
            )
                .hash(state);
        }
        ValidationErrorRecord::AggregateLevel {
            node_id,
            node_name,
            group_by_values,
            affected_rows,
            affected_original_rows,
            aggregate_values,
            condition,
            message,
            color,
            tags,
        } => {
            1u8.hash(state);
            (
                node_id,
                node_name,
                affected_rows,
                affected_original_rows,
                condition,
                message,
                color,
                tags,
            )
                .hash(state);
            hash_unordered_map(group_by_values, state);
            hash_unordered_map(aggregate_values, state);
        }
    }
}

fn hash_unordered_map<H: Hasher>(map: &HashMap<String, String>, state: &mut H) {
    // Hash each complete pair before combining: iteration order is randomized.
    // This consumes no sorted-key allocation on every incremental Run.
    let mut combined = [0u8; blake3::OUT_LEN];
    for (key, value) in map {
        let mut entry = blake3::Hasher::new();
        entry.update(&(key.len() as u64).to_le_bytes());
        entry.update(key.as_bytes());
        entry.update(&(value.len() as u64).to_le_bytes());
        entry.update(value.as_bytes());
        for (combined_byte, digest_byte) in combined.iter_mut().zip(entry.finalize().as_bytes()) {
            *combined_byte ^= digest_byte;
        }
    }
    map.len().hash(state);
    state.write(&combined);
}

pub(crate) fn row_index_to_key(row_index: usize) -> u64 {
    match u64::try_from(row_index) {
        Ok(row_key) => row_key,
        Err(_) => u64::MAX,
    }
}

/// Validation error types
#[derive(Error, Debug)]
pub enum PipelineValidationError {
    #[error("Missing required field: {0}")]
    MissingField(String),

    #[error("Invalid version: {0}")]
    InvalidVersion(String),

    #[error("Invalid node reference: {0}")]
    InvalidNodeReference(String),

    #[error("Cycle detected in pipeline graph")]
    CyclicDependency,

    #[error("Invalid file path: {0}")]
    InvalidFilePath(String),

    #[error("Unsupported validation policy field '{field}': {reason}")]
    UnsupportedValidationPolicy { field: String, reason: String },

    #[error("Invalid CSV delimiter: {0}")]
    InvalidDelimiter(String),

    #[error("Invalid Excel sheet name: {0}")]
    InvalidSheetName(String),

    #[error("Invalid transformation type: {0}")]
    InvalidTransformationType(String),

    #[error("Invalid pattern: {0}")]
    InvalidPattern(String),

    #[error("{0}")]
    InvalidStructuredSelector(String),

    #[error("Invalid condition expression: {0}")]
    InvalidExpression(String),

    #[error("Node ID not unique: {0}")]
    DuplicateNodeId(String),

    #[error(
        "Node '{node}' reads the unmatched output of node '{upstream}', which has no enabled ConditionalSplit"
    )]
    UnmatchedInputWithoutSplit {
        /// Node that reads the unmatched output.
        node: String,
        /// Referenced upstream node.
        upstream: String,
    },

    #[error("SqlQuery additional_tables table '{table}' maps to missing node '{node}'")]
    AdditionalTableNodeNotFound {
        /// SQL table name from the mapping key.
        table: String,
        /// Pipeline node ID from the mapping value.
        node: String,
    },

    #[error("validations[{index}].name must not be empty on node '{node}'")]
    EmptyValidationName {
        /// Node that holds the rule.
        node: String,
        /// `index` (JSON `order`) of the unnamed rule.
        index: u32,
    },

    #[error(
        "validations[{index}].name duplicates validation name '{name}' on node '{node}'"
    )]
    DuplicateValidationName {
        /// Node that holds the rules.
        node: String,
        /// Name claimed by an earlier rule.
        name: String,
        /// `index` (JSON `order`) of the later rule.
        index: u32,
    },

    #[error("Input node not found: {0}")]
    InputNodeNotFound(String),

    #[error("Column validation error: {0}")]
    ColumnValidation(String),

    #[error("Validation prerequisite failed: {0}")]
    ValidationPrerequisite(String),

    #[error("Node '{node}' has a Join transformation but no join_source")]
    MissingJoinSource { node: String },

    #[error(
        "Node '{node}' has a Join transformation mixed with {others} other transform(s). Join \
         must be the only transformation on a node."
    )]
    MixedJoinTransformation { node: String, others: usize },

    #[error(
        "node '{node}' enabled ConditionalSplit at transformations[{position}] must be the final \
         enabled transformation"
    )]
    ConditionalSplitNotLast { node: String, position: usize },

    #[error(
        "node '{node}' enabled Filter at transformations[{position}] has no predicate; set its \
         where_clause, params.where_clause, or params.condition"
    )]
    FilterHasNoPredicate { node: String, position: usize },

    #[error("Validation '{name}' is enabled but missing an expression")]
    MissingValidationExpression { name: String },

    #[error("Validation '{name}' is enabled but has an empty expression")]
    EmptyValidationExpression { name: String },

    #[error("{transformation} parameter '{parameter}': {reason}")]
    InvalidTransformationParameter {
        transformation: String,
        parameter: String,
        reason: String,
    },
}

// Row indices are the original input rows, so the UI highlights the right cells.
/// Structured validation error with location information - supports both row-level and aggregate-level errors
#[derive(Debug, Clone, PartialEq)]
pub enum ValidationErrorRecord {
    /// Row-level validation error (current behavior)
    RowLevel {
        /// Node ID for reliable lookups
        node_id: String,
        /// Node name for display
        node_name: String,
        /// Column where the validation failed
        column: String,
        /// Row index in the current node's dataframe (0-based)
        row: Option<usize>,
        /// Original row index in the source dataframe (0-based) - for UI highlighting
        original_row: Option<usize>,
        /// The actual value that failed validation (as string)
        value: Option<String>,
        /// The condition that failed
        condition: String,
        /// Error message
        message: String,
        /// Optional color for highlighting this error
        color: Option<String>,
        /// Tags associated with this validation error
        tags: Vec<String>,
    },

    /// Aggregate-level validation error (new functionality)
    AggregateLevel {
        /// Node ID for reliable lookups
        node_id: String,
        /// Node name for display
        node_name: String,
        /// Group-by column values (e.g., {"CompanyCode": "1030", "Department": "Sales"})
        group_by_values: HashMap<String, String>,
        /// All rows that belong to this group (indices in current dataframe)
        affected_rows: Vec<usize>,
        /// All original row indices for UI highlighting
        affected_original_rows: Vec<usize>,
        /// Aggregate values involved in the validation (e.g., {"DebitSum": "150000", "CreditSum": "148500"})
        aggregate_values: HashMap<String, String>,
        /// The condition that failed
        condition: String,
        /// Error message
        message: String,
        /// Optional color for highlighting this error
        color: Option<String>,
        /// Tags associated with this validation error
        tags: Vec<String>,
    },
}

/// Parameters for creating a row-level validation error
#[derive(Debug, Clone)]
pub struct RowLevelErrorParams {
    pub node_id: String,
    pub node_name: String,
    pub column: String,
    pub row: Option<usize>,
    pub original_row: Option<usize>,
    pub value: Option<String>,
    pub condition: String,
    pub message: String,
    pub color: Option<String>,
    pub tags: Vec<String>,
}

/// Parameters for creating an aggregate-level validation error
#[derive(Debug, Clone)]
pub struct AggregateLevelErrorParams {
    pub node_id: String,
    pub node_name: String,
    pub group_by_values: HashMap<String, String>,
    pub affected_rows: Vec<usize>,
    pub affected_original_rows: Vec<usize>,
    pub aggregate_values: HashMap<String, String>,
    pub condition: String,
    pub message: String,
    pub color: Option<String>,
    pub tags: Vec<String>,
}

// Helper methods for backward compatibility and easy access
impl ValidationErrorRecord {
    /// Create a row-level validation error using parameter struct
    pub fn new_row_level(params: RowLevelErrorParams) -> Self {
        ValidationErrorRecord::RowLevel {
            node_id: params.node_id,
            node_name: params.node_name,
            column: params.column,
            row: params.row,
            original_row: params.original_row,
            value: params.value,
            condition: params.condition,
            message: params.message,
            color: params.color,
            tags: params.tags,
        }
    }

    /// Create an aggregate-level validation error using parameter struct
    pub fn new_aggregate_level(params: AggregateLevelErrorParams) -> Self {
        ValidationErrorRecord::AggregateLevel {
            node_id: params.node_id,
            node_name: params.node_name,
            group_by_values: params.group_by_values,
            affected_rows: params.affected_rows,
            affected_original_rows: params.affected_original_rows,
            aggregate_values: params.aggregate_values,
            condition: params.condition,
            message: params.message,
            color: params.color,
            tags: params.tags,
        }
    }

    /// Get the node ID regardless of error type
    pub fn node_id(&self) -> &str {
        match self {
            ValidationErrorRecord::RowLevel { node_id, .. } => node_id,
            ValidationErrorRecord::AggregateLevel { node_id, .. } => node_id,
        }
    }

    /// Get the node name regardless of error type
    pub fn node_name(&self) -> &str {
        match self {
            ValidationErrorRecord::RowLevel { node_name, .. } => node_name,
            ValidationErrorRecord::AggregateLevel { node_name, .. } => node_name,
        }
    }

    /// Get the condition regardless of error type
    pub fn condition(&self) -> &str {
        match self {
            ValidationErrorRecord::RowLevel { condition, .. } => condition,
            ValidationErrorRecord::AggregateLevel { condition, .. } => condition,
        }
    }

    /// Get the message regardless of error type
    pub fn message(&self) -> &str {
        match self {
            ValidationErrorRecord::RowLevel { message, .. } => message,
            ValidationErrorRecord::AggregateLevel { message, .. } => message,
        }
    }

    /// Get the color regardless of error type
    pub fn color(&self) -> Option<&str> {
        match self {
            ValidationErrorRecord::RowLevel { color, .. } => color.as_deref(),
            ValidationErrorRecord::AggregateLevel { color, .. } => color.as_deref(),
        }
    }

    /// Get the tags regardless of error type
    pub fn tags(&self) -> &[String] {
        match self {
            ValidationErrorRecord::RowLevel { tags, .. } => tags,
            ValidationErrorRecord::AggregateLevel { tags, .. } => tags,
        }
    }

    /// Check if this is a row-level error
    pub fn is_row_level(&self) -> bool {
        matches!(self, ValidationErrorRecord::RowLevel { .. })
    }

    /// Check if this is an aggregate-level error
    pub fn is_aggregate_level(&self) -> bool {
        matches!(self, ValidationErrorRecord::AggregateLevel { .. })
    }

    /// Get the public row key (only for row-level errors).
    pub fn row(&self) -> Option<u64> {
        match self {
            ValidationErrorRecord::RowLevel { row, .. } => row.map(row_index_to_key),
            ValidationErrorRecord::AggregateLevel { .. } => None,
        }
    }

    /// Get the column name (only for row-level errors)
    pub fn column(&self) -> Option<&str> {
        match self {
            ValidationErrorRecord::RowLevel { column, .. } => Some(column),
            ValidationErrorRecord::AggregateLevel { .. } => None,
        }
    }

    /// Get the value that failed validation (only for row-level errors)
    pub fn value(&self) -> Option<&str> {
        match self {
            ValidationErrorRecord::RowLevel { value, .. } => value.as_deref(),
            ValidationErrorRecord::AggregateLevel { .. } => None,
        }
    }
}
