//! Column tracking module for pruning unused columns
//!
//! This module analyzes transformation dependencies to identify which columns
//! are actually needed, allowing early pruning of unused columns.

use crate::executor::ExecutorError;
use crate::schema::{Node, OutputMode, Pipeline, Transformation};
use crate::transformation_semantics::{
    BuiltinTransformationSemantics, ColumnSetEffect, TransformationSemantics,
};
use crate::utils::where_clause_cache::{get_cached_column_dependencies, WhereClauseLookup};
use crate::InputSource;
use std::collections::{HashMap, HashSet};

const DEFAULT_TRACKER_CAPACITY_COUNT: u32 = 16;

// Optimized WHERE clause operators as const array
const WHERE_OPERATORS: &[&str] = &[
    "=", "!=", "<", ">", "<=", ">=", "AND", "OR", "NOT", "IN", "MATCHES",
];

/// Tracks column usage throughout the pipeline
#[derive(Debug, Clone)]
pub struct ColumnTracker {
    /// Maps node ID to set of columns required by that node
    pub required_columns: HashMap<String, HashSet<String>>,
    /// Maps node ID to set of columns produced by that node
    pub produced_columns: HashMap<String, HashSet<String>>,
    /// Maps node ID to columns that must be preserved for final output
    pub output_columns: HashMap<String, HashSet<String>>,
}

impl Default for ColumnTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl ColumnTracker {
    /// Create a new column tracker
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_TRACKER_CAPACITY_COUNT)
    }

    /// Create a new column tracker with specified capacity hint
    pub fn with_capacity(capacity_count: u32) -> Self {
        let cap = match usize::try_from(capacity_count) {
            Ok(n) => n,
            Err(_) => usize::MAX,
        };

        Self {
            required_columns: HashMap::with_capacity(cap),
            produced_columns: HashMap::with_capacity(cap),
            output_columns: HashMap::with_capacity(cap),
        }
    }

    /// Analyze a pipeline to determine column requirements using built-in semantics.
    pub fn analyze_pipeline(&mut self, pipeline: &Pipeline) -> Result<(), ExecutorError> {
        self.analyze_pipeline_with_semantics(pipeline, &BuiltinTransformationSemantics::new())
    }

    /// Analyze a pipeline to determine column requirements with an explicit semantics provider.
    pub fn analyze_pipeline_with_semantics<S>(
        &mut self,
        pipeline: &Pipeline,
        semantics: &S,
    ) -> Result<(), ExecutorError>
    where
        S: TransformationSemantics,
    {
        // First pass: identify what columns each node requires and produces
        for node in &pipeline.pipeline {
            self.analyze_node_with_semantics(node, semantics)?;
        }

        // Second pass: propagate requirements backward through dependencies
        self.propagate_requirements(pipeline)?;

        Ok(())
    }

    /// Analyze a single node with an explicit semantics provider.
    fn analyze_node_with_semantics<S>(
        &mut self,
        node: &Node,
        semantics: &S,
    ) -> Result<(), ExecutorError>
    where
        S: TransformationSemantics,
    {
        let mut required = HashSet::new();
        let mut produced = HashSet::new();

        // Start with columns from input
        if let Some(input_df) = &node.input_df {
            for col in input_df.get_column_names() {
                produced.insert(col.to_string());
            }
        }

        // Analyze each transformation
        for transform in &node.transformations {
            if !transform.enabled {
                continue;
            }

            // Determine required columns for this transformation
            let transform_required = self.get_transformation_requirements(transform)?;
            required.extend(transform_required);

            // Determine produced columns
            match semantics.column_set_effect(&transform.type_name) {
                ColumnSetEffect::PreservesColumns => {}
                ColumnSetEffect::MayProduceColumn => match &transform.output_mode {
                    OutputMode::Replace => {
                        // Column is modified in place
                        produced.insert(transform.column.clone());
                    }
                    OutputMode::NewColumn => {
                        // New column is created
                        let new_col = format!("{}_{}", transform.column, transform.type_name);
                        produced.insert(new_col);
                    }
                    OutputMode::CustomColumn(name) => {
                        // Custom column is created
                        produced.insert(name.clone());
                    }
                },
            }
        }

        self.required_columns.insert(node.id.clone(), required);
        self.produced_columns
            .insert(node.id.clone(), produced.clone());

        // Initially, assume all produced columns are needed for output
        // This will be refined in propagate_requirements
        self.output_columns.insert(node.id.clone(), produced);

        Ok(())
    }

    /// Get columns required by a transformation
    fn get_transformation_requirements(
        &self,
        transform: &Transformation,
    ) -> Result<HashSet<String>, ExecutorError> {
        let mut required = HashSet::new();

        // Check if columns are stored in params (for multi-column transforms like Concatenate)
        let has_columns_param = transform
            .params
            .as_ref()
            .map(|p| p.contains_key("columns"))
            .unwrap_or(false);

        // Primary column (if not empty - some transformations like Filter don't have one)
        // Skip if columns param exists (those transforms store columns in params, not in column field)
        if !transform.column.is_empty() && !has_columns_param {
            required.insert(transform.column.clone());
        }

        // Check parameters for column references
        if let Some(params) = &transform.params {
            // Common column reference parameters
            if let Some(other_col) = params.get("other_column") {
                required.insert(other_col.clone());
            }

            // Sort columns
            if let Some(by_str) = params.get("by") {
                if let Ok(by_cols) = serde_json::from_str::<Vec<String>>(by_str) {
                    required.extend(by_cols);
                }
            }

            // Deduplicate subset
            if let Some(subset_str) = params.get("subset") {
                if let Ok(subset) = serde_json::from_str::<Vec<String>>(subset_str) {
                    required.extend(subset);
                }
            }

            // Concatenate columns (multi-column transforms)
            if let Some(columns_str) = params.get("columns") {
                if let Ok(columns) = serde_json::from_str::<Vec<String>>(columns_str) {
                    required.extend(columns);
                }
            }
        }

        // Parse WHERE clause for column references
        if let Some(where_clause) = &transform.where_clause {
            required.extend(self.extract_columns_from_where_clause(where_clause));
        }

        // Parse condition parameter for column references
        if let Some(params) = &transform.params {
            if let Some(condition) = params.get("condition") {
                required.extend(self.extract_columns_from_condition(condition));
            }
        }

        Ok(required)
    }

    /// Extract column names from a WHERE clause (cached)
    pub fn extract_columns_from_where_clause(&self, where_clause: &str) -> HashSet<String> {
        // Use cached column extraction for performance
        get_cached_column_dependencies(
            WhereClauseLookup {
                clause: where_clause,
                transformation_type: "WHERE_clause",
            },
            |clause| {
                let mut columns = HashSet::new();

                // Simple extraction - look for identifiers that might be column names
                // This is a simplified approach; a full parser would be more accurate
                let tokens = clause.split_whitespace();

                for token in tokens {
                    // Skip operators and literals
                    if WHERE_OPERATORS.contains(&token.to_uppercase().as_str()) {
                        continue;
                    }
                    if token.starts_with('"') || token.starts_with('\'') {
                        continue;
                    }
                    if token.parse::<f64>().is_ok() {
                        continue;
                    }
                    if token == "true" || token == "false" {
                        continue;
                    }

                    // Likely a column name
                    let clean_token = token.trim_matches(|c| c == '(' || c == ')' || c == ',');
                    if !clean_token.is_empty() {
                        columns.insert(clean_token.to_string());
                    }
                }

                columns
            },
        )
    }

    /// Extract column names from a condition string
    fn extract_columns_from_condition(&self, condition: &str) -> HashSet<String> {
        // Use the same logic as WHERE clause extraction
        self.extract_columns_from_where_clause(condition)
    }

    /// Propagate column requirements backward through the pipeline
    fn propagate_requirements(&mut self, pipeline: &Pipeline) -> Result<(), ExecutorError> {
        // Build dependency graph
        // Pre-allocate based on pipeline size for dependency tracking
        let mut dependents: HashMap<String, Vec<String>> =
            HashMap::with_capacity(pipeline.pipeline.len());
        for node in &pipeline.pipeline {
            if let Some(deps) = self.get_node_dependents(node.input_source.as_str(), pipeline) {
                dependents.insert(node.input_source.to_string(), deps);
            }
        }

        // Start from output nodes and work backward
        let output_nodes: Vec<String> = pipeline
            .pipeline
            .iter()
            .filter(|node| {
                // A node is an output node if no other node depends on it
                !pipeline
                    .pipeline
                    .iter()
                    .any(|other| other.input_source == InputSource::Node(node.id.clone()))
            })
            .map(|node| node.id.clone())
            .collect();

        // For each output node, all its produced columns are needed
        for output_id in &output_nodes {
            if let Some(produced) = self.produced_columns.get(output_id).cloned() {
                self.output_columns.insert(output_id.clone(), produced);
            }
        }

        // Propagate requirements backward
        let mut to_process = output_nodes;
        let mut processed = HashSet::new();

        while let Some(node_id) = to_process.pop() {
            if processed.contains(&node_id) {
                continue;
            }
            processed.insert(node_id.clone());

            // Find the node
            if let Some(node) = pipeline.pipeline.iter().find(|n| n.id == node_id) {
                // Determine what columns this node needs from its input
                let mut input_requirements = HashSet::new();

                // Add columns required by transformations
                if let Some(required) = self.required_columns.get(&node_id) {
                    input_requirements.extend(required.clone());
                }

                // Add columns that need to pass through
                if let Some(output_cols) = self.output_columns.get(&node_id) {
                    // Columns that are in output but not produced by this node
                    // must come from input
                    if let Some(produced) = self.produced_columns.get(&node_id) {
                        for col in output_cols {
                            if !produced.contains(col) {
                                input_requirements.insert(col.clone());
                            }
                        }
                    }
                }

                // Update requirements for the input node
                if let InputSource::Node(ref input_id) = node.input_source {
                    let current_output = self.output_columns.entry(input_id.clone()).or_default();
                    current_output.extend(input_requirements);

                    // Add to processing queue
                    if !processed.contains(input_id) {
                        to_process.push(input_id.clone());
                    }
                }
            }
        }

        Ok(())
    }

    /// Get nodes that depend on a given source
    fn get_node_dependents(&self, source: &str, pipeline: &Pipeline) -> Option<Vec<String>> {
        // Pre-allocate based on typical dependency count (1-5 nodes)
        let mut dependents = Vec::with_capacity(5);
        for node in &pipeline.pipeline {
            if node.input_source.as_str() == source {
                dependents.push(node.id.clone());
            }
        }

        if dependents.is_empty() {
            None
        } else {
            Some(dependents)
        }
    }

    /// Get the columns that should be selected for a node's input
    pub fn get_input_columns(&self, node_id: &str) -> Option<&HashSet<String>> {
        self.output_columns.get(node_id)
    }

    /// Check if column pruning would be beneficial for a node
    pub fn should_prune_columns(&self, node_id: &str) -> bool {
        if let (Some(produced), Some(output)) = (
            self.produced_columns.get(node_id),
            self.output_columns.get(node_id),
        ) {
            // Prune if we're using less than 80% of available columns
            let usage_ratio = output.len() as f64 / produced.len().max(1) as f64;
            usage_ratio < 0.8
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_types::parsed::TransformationType;

    const NODE_ID: &str = "node_1";
    const PRODUCED_UPPERCASE_COLUMN: &str = "name_UpperCase";

    #[test]
    fn injected_builtin_column_tracker_matches_default_wrapper() {
        let pipeline = pipeline_with_transformations(["UpperCase", "Filter", "Aggregate"]);
        let mut default_tracker = ColumnTracker::new();
        let mut injected_tracker = ColumnTracker::new();
        let semantics = BuiltinTransformationSemantics::new();

        default_tracker
            .analyze_pipeline(&pipeline)
            .expect("default column tracking should pass");
        injected_tracker
            .analyze_pipeline_with_semantics(&pipeline, &semantics)
            .expect("injected built-in column tracking should pass");

        assert_eq!(
            default_tracker.required_columns,
            injected_tracker.required_columns
        );
        assert_eq!(
            default_tracker.produced_columns,
            injected_tracker.produced_columns
        );
        assert_eq!(
            default_tracker.output_columns,
            injected_tracker.output_columns
        );
    }

    #[test]
    fn injected_column_tracker_provider_controls_column_effect() {
        let pipeline = pipeline_with_transformations(["UpperCase"]);
        let semantics =
            crate::transformation_semantics::test_support::RejectingTransformationSemantics::new(
                TransformationType::UpperCase,
            );
        let mut default_tracker = ColumnTracker::new();
        let mut injected_tracker = ColumnTracker::new();

        default_tracker
            .analyze_pipeline(&pipeline)
            .expect("default column tracking should pass");
        injected_tracker
            .analyze_pipeline_with_semantics(&pipeline, &semantics)
            .expect("injected column tracking should pass");

        assert!(
            default_tracker.produced_columns[NODE_ID].contains(PRODUCED_UPPERCASE_COLUMN),
            "default semantics should produce a new uppercase column"
        );
        assert!(
            !injected_tracker.produced_columns[NODE_ID].contains(PRODUCED_UPPERCASE_COLUMN),
            "rejecting semantics should preserve the incoming column set"
        );
    }

    fn pipeline_with_transformations<const N: usize>(type_names: [&str; N]) -> Pipeline {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new(NODE_ID, "Node 1");
        for type_name in type_names {
            let mut transformation = Transformation::new(type_name, "name", "semantic test");
            transformation.output_mode = OutputMode::NewColumn;
            node.transformations.push(transformation);
        }
        pipeline.pipeline.push(node);
        pipeline
    }
}
