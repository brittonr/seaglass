//! Column dependency analysis for lazy execution
//!
//! This module analyzes transformations to determine required input columns
//! and output columns for optimization and column pruning.

use super::OptimizedTransformation;
use crate::executor::ExecutorError;
use seaglass_types::pipeline::transformation::OutputMode;
use std::collections::HashSet;

/// Analyzes column dependencies in transformations
pub struct ColumnAnalyzer;

impl ColumnAnalyzer {
    /// Create a new column analyzer
    pub fn new() -> Self {
        Self
    }

    /// Calculate required input columns for a set of transformations
    pub fn calculate_required_columns(
        &self,
        _transformations: &[OptimizedTransformation],
    ) -> Result<Vec<String>, ExecutorError> {
        // For safety, return empty vector which means "select all columns"
        // This ensures we don't accidentally drop columns that are needed
        // Future optimization can be more aggressive about column pruning
        Ok(Vec::new())
    }

    /// Calculate required input columns with schema awareness
    pub fn calculate_required_columns_with_schema(
        &self,
        transformations: &[OptimizedTransformation],
        _input_columns: &[String],
    ) -> Result<Vec<String>, ExecutorError> {
        let mut required_columns = HashSet::new();

        for opt_transform in transformations {
            match opt_transform {
                OptimizedTransformation::Single(transform) => {
                    // Add the primary column being transformed
                    required_columns.insert(transform.column.clone());

                    // Extract columns from WHERE clause if present
                    if let Some(where_clause) = &transform.where_clause {
                        let where_columns = self.extract_columns_from_condition(where_clause);
                        required_columns.extend(where_columns);
                    }

                    // Extract columns from transformation parameters
                    if let Some(params) = &transform.params {
                        for value in params.values() {
                            // If a parameter value looks like a column name (no spaces, alphanumeric+underscore)
                            if value.chars().all(|c| c.is_alphanumeric() || c == '_')
                                && !value.is_empty()
                            {
                                // Common parameter names that reference other columns
                                if params.keys().any(|k| {
                                    k == "other_column" || k == "column" || k.ends_with("_column")
                                }) {
                                    required_columns.insert(value.clone());
                                }
                            }
                        }
                    }
                }
                OptimizedTransformation::Combined {
                    transformations, ..
                } => {
                    // For combined transformations, include all referenced columns
                    for transform in transformations {
                        required_columns.insert(transform.column.clone());
                        if let Some(where_clause) = &transform.where_clause {
                            let where_columns = self.extract_columns_from_condition(where_clause);
                            required_columns.extend(where_columns);
                        }
                    }
                }
                OptimizedTransformation::RowOperation { transformation, .. } => {
                    // Row operations may need all columns for filtering/sorting
                    required_columns.insert(transformation.column.clone());
                    if let Some(where_clause) = &transformation.where_clause {
                        let where_columns = self.extract_columns_from_condition(where_clause);
                        required_columns.extend(where_columns);
                    }
                }
                OptimizedTransformation::ExecutorManaged(_) => {
                    // Executor-owned operations may observe or change any column.
                    // Do not prune inputs based on the column name of their invocation.
                    return Ok(Vec::new());
                }
            }
        }

        Ok(required_columns.into_iter().collect())
    }

    /// Tiger Style: Maximum words to analyze in a WHERE clause to prevent unbounded iteration.
    /// Most real WHERE clauses have <100 words. Set to 1000 for safety margin.
    const MAX_CONDITION_WORDS: usize = 1000;

    /// Tiger Style: Maximum columns to extract to prevent memory exhaustion.
    const MAX_EXTRACTED_COLUMNS: usize = 500;

    /// Extract column names from WHERE clause conditions
    pub fn extract_columns_from_condition(&self, condition: &str) -> HashSet<String> {
        let mut columns = HashSet::new();

        // Tiger Style: Simple heuristic-based extraction with explicit bounds
        // Look for patterns that suggest column names
        let words: Vec<&str> = condition
            .split_whitespace()
            .filter(|word| !word.is_empty())
            .take(Self::MAX_CONDITION_WORDS) // Tiger Style: Explicit iteration bound
            .collect();

        for word in words {
            // Tiger Style: Stop early if we've found too many potential columns
            if columns.len() >= Self::MAX_EXTRACTED_COLUMNS {
                break;
            }

            // Remove common operators and values
            let cleaned = word.trim_matches(|c| "()\"'`".contains(c)).to_lowercase();

            // Skip operators, functions, and literal values
            if !is_operator_or_literal(&cleaned) {
                // If it looks like a column name (alphanumeric + underscore, not pure number)
                if cleaned.chars().all(|c| c.is_alphanumeric() || c == '_')
                    && !cleaned.chars().all(|c| c.is_ascii_digit())
                    && !cleaned.is_empty()
                {
                    columns.insert(cleaned);
                }
            }
        }

        columns
    }

    /// Calculate output columns for a set of transformations
    pub fn calculate_output_columns(
        &self,
        transformations: &[OptimizedTransformation],
        input_columns: &[String],
    ) -> Result<Vec<String>, ExecutorError> {
        // Tiger Style: Use HashSet for O(1) column existence checks instead of Vec.contains() O(n)
        // This improves performance from O(n*m) to O(n+m) where n=transforms, m=columns
        let mut seen_columns: HashSet<String> = input_columns.iter().cloned().collect();
        let mut output_columns = input_columns.to_vec();

        for opt_transform in transformations {
            match opt_transform {
                OptimizedTransformation::Single(transform) => {
                    match &transform.output_mode {
                        OutputMode::NewColumn => {
                            // Add new column with standard naming convention
                            let new_col_name =
                                format!("{}_{}", transform.column, transform.type_name);
                            if seen_columns.insert(new_col_name.clone()) {
                                output_columns.push(new_col_name);
                            }
                        }
                        OutputMode::CustomColumn(name) => {
                            // Add custom named column
                            if seen_columns.insert(name.clone()) {
                                output_columns.push(name.clone());
                            }
                        }
                        OutputMode::Replace => {
                            // Column already exists, no change to output schema
                        }
                    }
                }
                OptimizedTransformation::Combined { output_column, .. } => {
                    // Add the combined output column
                    if seen_columns.insert(output_column.clone()) {
                        output_columns.push(output_column.clone());
                    }
                }
                OptimizedTransformation::RowOperation { .. } => {
                    // Row operations don't change the column schema
                }
                OptimizedTransformation::ExecutorManaged(_) => {
                    // The optimizer cannot assume an unchanged output schema after
                    // an executor-managed operation (Export itself is pass-through).
                    return Ok(Vec::new());
                }
            }
        }

        Ok(output_columns)
    }
}

/// Check if a word is an operator, function, or literal value
fn is_operator_or_literal(word: &str) -> bool {
    matches!(
        word,
        "and"
            | "or"
            | "not"
            | "in"
            | "like"
            | "matches"
            | "is"
            | "null"
            | "true"
            | "false"
            | "exists"
            | "between"
            | "case"
            | "when"
            | "then"
            | "else"
            | "end"
            | "select"
            | "from"
            | "where"
            | "order"
            | "by"
            | "group"
            | "having"
            | "limit"
            | "offset"
            | "distinct"
            | "count"
            | "sum"
            | "avg"
            | "min"
            | "max"
            | "length"
            | "upper"
            | "lower"
            | "trim"
            | "substr"
            | "substring"
            | "replace"
            | "contains"
            | "="
            | "!="
            | "<>"
            | "<"
            | ">"
            | "<="
            | ">="
            | "+"
            | "-"
            | "*"
            | "/"
            | "%"
            | "("
            | ")"
            | ","
            | ";"
            | "'"
            | "\""
            | "`"
    ) || word.chars().all(|c| c.is_ascii_digit() || c == '.')
}

impl Default for ColumnAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}
