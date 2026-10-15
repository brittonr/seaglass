//! Query planning for lazy execution
//!
//! This module handles building and optimizing query plans for lazy DataFrame operations.

use super::{LazyQueryPlan, OptimizedTransformation};
use crate::executor::ExecutorError;
use crate::schema::{Node, Transformation};
use crate::transformation_semantics::{
    BuiltinTransformationSemantics, LazyExecutionShape, TransformationSemantics,
};

/// Builds query plans for pipeline nodes
pub struct QueryPlanner;

impl QueryPlanner {
    /// Create a new query planner
    pub fn new() -> Self {
        Self
    }

    /// Build a query plan for a single node using built-in semantics.
    pub fn build_node_plan(&self, node: &Node) -> Result<LazyQueryPlan, ExecutorError> {
        self.build_node_plan_with_semantics(node, &BuiltinTransformationSemantics::new())
    }

    /// Build a query plan for a single node using an explicit semantics provider.
    pub fn build_node_plan_with_semantics<S>(
        &self,
        node: &Node,
        semantics: &S,
    ) -> Result<LazyQueryPlan, ExecutorError>
    where
        S: TransformationSemantics,
    {
        // Convert enabled transformations to optimized format
        let optimized_transformations: Vec<OptimizedTransformation> = node
            .transformations
            .iter()
            .filter(|t| t.enabled)
            .filter_map(|t| match semantics.lazy_execution_shape(&t.type_name) {
                LazyExecutionShape::PostExecution => None,
                LazyExecutionShape::ExecutorManaged => {
                    Some(OptimizedTransformation::ExecutorManaged(t.clone()))
                }
                LazyExecutionShape::RowOperation => Some(OptimizedTransformation::RowOperation {
                    operation_type: t.type_name.to_string(),
                    transformation: t.clone(),
                }),
                LazyExecutionShape::ColumnOperation => {
                    Some(OptimizedTransformation::Single(t.clone()))
                }
            })
            .collect();

        // Create initial plan
        let plan = LazyQueryPlan {
            node_id: node.id.clone(),
            input_source: node.input_source.to_string(),
            transformations: optimized_transformations,
            required_input_columns: Vec::new(), // Will be calculated during optimization
            output_columns: Vec::new(),         // Will be calculated during optimization
        };

        Ok(plan)
    }

    /// Optimize transformations by combining compatible operations
    pub fn optimize_transformations(
        &self,
        transformations: &[OptimizedTransformation],
    ) -> Result<Vec<OptimizedTransformation>, ExecutorError> {
        // For now, return transformations as-is
        // Future optimization can combine compatible transformations here
        Ok(transformations.to_vec())
    }

    /// Check if two transformations can be combined into a single operation
    pub fn can_combine_transformations(&self, _t1: &Transformation, _t2: &Transformation) -> bool {
        // Basic rules for combination:
        // 1. Both must be column transformations (not row operations)
        // 2. Both must operate on the same column
        // 3. Both must be replace mode (not creating new columns)

        // For now, be conservative and don't combine transformations
        // Future optimization can implement smart combination logic
        false
    }

    /// Create a combined transformation from multiple compatible transformations
    pub fn create_combined_transformation(
        &self,
        _transforms: Vec<Transformation>,
    ) -> Result<OptimizedTransformation, ExecutorError> {
        // Transformation fusion (merging compatible row-level ops into one pass)
        // is not yet implemented. Return an error so callers fall back to sequential execution.
        Err(ExecutorError::TransformationFailed(
            "Transformation combination not yet implemented".to_string(),
        ))
    }
}

impl Default for QueryPlanner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semantic_query_plan_classifies_filter_as_row_operation() {
        let planner = QueryPlanner::new();
        let mut node = Node::new("node_1", "Node 1");
        node.transformations
            .push(Transformation::new("Filter", "", "filter rows"));

        let plan = planner
            .build_node_plan(&node)
            .expect("semantic row operation should plan");

        assert!(matches!(
            plan.transformations.as_slice(),
            [OptimizedTransformation::RowOperation { operation_type, .. }] if operation_type == "Filter"
        ));
    }

    #[test]
    fn semantic_query_plan_skips_post_execution_conditional_split() {
        let planner = QueryPlanner::new();
        let mut node = Node::new("node_1", "Node 1");
        node.transformations.push(Transformation::new(
            "ConditionalSplit",
            "*",
            "post execution split",
        ));

        let plan = planner
            .build_node_plan(&node)
            .expect("post execution semantic shape should plan");

        assert!(plan.transformations.is_empty());
    }

    #[test]
    fn injected_builtin_query_plan_matches_default_wrapper() {
        let planner = QueryPlanner::new();
        let node =
            node_with_transformations(["UpperCase", "Add", "Filter", "Aggregate", "SqlQuery"]);
        let semantics = BuiltinTransformationSemantics::new();

        let default_plan = planner
            .build_node_plan(&node)
            .expect("default planner should build");
        let injected_plan = planner
            .build_node_plan_with_semantics(&node, &semantics)
            .expect("injected built-in planner should build");

        assert_eq!(
            plan_signature(&default_plan.transformations),
            plan_signature(&injected_plan.transformations)
        );
    }

    #[test]
    fn injected_query_planner_provider_controls_lazy_shape() {
        let planner = QueryPlanner::new();
        let node = node_with_transformations(["Filter"]);
        let semantics =
            crate::transformation_semantics::test_support::RejectingTransformationSemantics::new(
                seaglass_types::parsed::TransformationType::Filter,
            );

        let plan = planner
            .build_node_plan_with_semantics(&node, &semantics)
            .expect("injected planner should build");

        assert!(
            plan.transformations.is_empty(),
            "rejecting semantics marks Filter as post-execution and skips lazy planning"
        );
    }

    fn node_with_transformations<const N: usize>(type_names: [&str; N]) -> Node {
        let mut node = Node::new("node_1", "Node 1");
        for type_name in type_names {
            node.transformations
                .push(Transformation::new(type_name, "value", "semantic test"));
        }
        node
    }

    fn plan_signature(transformations: &[OptimizedTransformation]) -> Vec<String> {
        transformations
            .iter()
            .map(|transformation| match transformation {
                OptimizedTransformation::Single(transformation) => {
                    format!("single:{}", transformation.type_name)
                }
                OptimizedTransformation::ExecutorManaged(transformation) => {
                    format!("managed:{}", transformation.type_name)
                }
                OptimizedTransformation::Combined {
                    transformations, ..
                } => {
                    format!("combined:{}", transformations.len())
                }
                OptimizedTransformation::RowOperation { operation_type, .. } => {
                    format!("row:{operation_type}")
                }
            })
            .collect()
    }
}
