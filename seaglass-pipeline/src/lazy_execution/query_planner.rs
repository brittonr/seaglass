//! Query planning for lazy execution
//!
//! This module builds per-node query plans for lazy DataFrame operations.

use super::{LazyQueryPlan, OptimizedTransformation};
use crate::executor::ExecutorError;
use crate::schema::Node;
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
        // The planner owns these transforms; sort here so lazy, materialized,
        // executor-managed, and projection paths all see the same stable order.
        let mut optimized_transformations: Vec<OptimizedTransformation> = node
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
        optimized_transformations.sort_by_key(|operation| match operation {
            OptimizedTransformation::Single(transform)
            | OptimizedTransformation::ExecutorManaged(transform)
            | OptimizedTransformation::RowOperation {
                transformation: transform,
                ..
            } => transform.index,
        });

        Ok(LazyQueryPlan {
            node_id: node.id.to_string(),
            input_source: node.input_source.to_string(),
            transformations: optimized_transformations,
        })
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
    use crate::schema::Transformation;

    #[test]
    fn semantic_query_plan_classifies_filter_as_row_operation() {
        let planner = QueryPlanner::new();
        let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Node 1");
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
        let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Node 1");
        node.transformations.push(Transformation::new(
            "ConditionalSplit",
            "*",
            "post execution split",
        ));

        let plan = planner
            .build_node_plan(&node)
            .expect("post execution semantic shape should plan");

        assert_eq!(plan.transformations.len(), 0);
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

        assert_eq!(
            plan.transformations.len(),
            0,
            "rejecting semantics marks Filter as post-execution and skips lazy planning"
        );
    }

    fn node_with_transformations<const N: usize>(type_names: [&str; N]) -> Node {
        let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Node 1");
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
                OptimizedTransformation::RowOperation { operation_type, .. } => {
                    format!("row:{operation_type}")
                }
            })
            .collect()
    }
}
