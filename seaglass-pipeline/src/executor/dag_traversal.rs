// DAG (Directed Acyclic Graph) traversal logic for the pipeline executor.
//
// This module contains all logic related to managing pipeline execution order,
// dependency resolution, and ensuring the pipeline forms a valid DAG.

use crate::cache::port::CacheCapability;
use crate::memory::PipelineMemoryTracker;
use crate::schema::{Node, Pipeline};
use chrono::{DateTime, Utc};
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use std::collections::HashMap;

use super::ExecutorError;

/// Sort nodes in topological order to ensure dependencies are processed first.
///
/// Delegates to `PipelineDag` for the actual topological sort.
pub fn topological_sort(nodes: &[Node]) -> Result<Vec<String>, ExecutorError> {
    tracing::debug!("Starting topological sort for {} nodes", nodes.len());

    // AIDEV-NOTE: Cycle detection prevents infinite loops in pipeline execution
    let dag = crate::dag::PipelineDag::from_nodes(nodes);
    dag.topological_sort()
        .map_err(|_| ExecutorError::CyclicDependency)
}

/// Execute nodes in their dependency order.
///
/// Deprecated: use [`execute_nodes_in_order_at`] when deterministic SQL timestamp
/// behavior matters.
#[deprecated(
    since = "0.1.0",
    note = "use execute_nodes_in_order_at with an explicit timestamp"
)]
pub fn execute_nodes_in_order(
    pipeline: &mut Pipeline,
    node_outputs: &mut HashMap<String, SharedDataFrame>,
    cache: &CacheCapability,
    memory_tracker: &mut Option<PipelineMemoryTracker>,
    options: &crate::executor::ExecutionOptions,
) -> Result<(), ExecutorError> {
    execute_nodes_in_order_at(
        pipeline,
        node_outputs,
        cache,
        memory_tracker,
        options,
        crate::executor::execution_timestamp_boundary(),
    )
}

/// Execute nodes in their dependency order with an explicit execution timestamp.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::too_many_parameters,
        reason = "public compatibility entry point threads executor runtime handles explicitly"
    )
)]
pub fn execute_nodes_in_order_at(
    pipeline: &mut Pipeline,
    node_outputs: &mut HashMap<String, SharedDataFrame>,
    cache: &CacheCapability,
    memory_tracker: &mut Option<PipelineMemoryTracker>,
    options: &crate::executor::ExecutionOptions,
    now_utc: DateTime<Utc>,
) -> Result<(), ExecutorError> {
    use crate::debug::ExecutorDebugger;

    debug_assert!(
        pipeline
            .pipeline
            .iter()
            .all(|node| !node.id.trim().is_empty()),
        "pipeline nodes must have stable non-empty ids"
    );
    debug_assert!(
        node_outputs.keys().all(|key| !key.trim().is_empty()),
        "node output keys must not be empty"
    );

    validate_node_dependencies(pipeline)?;

    let ordered_nodes = topological_sort(&pipeline.pipeline)?;

    tracing::debug!(
        "Executing {} nodes in topological order",
        ordered_nodes.len()
    );

    for node_id in ordered_nodes {
        let node_idx = find_node_index(pipeline, &node_id)?;

        // Log node dependencies
        let node = &pipeline.pipeline[node_idx];
        let mut deps = match &node.input_source {
            crate::InputSource::Original | crate::InputSource::File => Vec::new(),
            crate::InputSource::Node(source_node_id)
            | crate::InputSource::NodeUnmatched(source_node_id) => {
                vec![source_node_id.clone()]
            }
        };
        // Include join_source in dependency tracking
        if let Some(
            crate::InputSource::Node(ref join_id) | crate::InputSource::NodeUnmatched(ref join_id),
        ) = node.join_source
        {
            deps.push(join_id.clone());
        }
        ExecutorDebugger::log_dependency_resolution(&node_id, &deps);

        super::node_execution::process_node(
            pipeline,
            super::node_execution::ProcessNodeRequest::new(
                node_idx,
                node_outputs,
                cache,
                memory_tracker,
                options,
                now_utc,
            ),
        )?;
    }
    Ok(())
}

/// Find the index of a node by ID
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "pipeline node indexes are Vec indexes"
    )
)]
pub fn find_node_index(pipeline: &Pipeline, node_id: &str) -> Result<usize, ExecutorError> {
    pipeline
        .pipeline
        .iter()
        .position(|n| n.id == node_id)
        .ok_or_else(|| ExecutorError::NodeDependency(format!("Node not found: {node_id}")))
}

/// Get input DataFrame for a specific node based on its input source
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "pipeline node indexes are Vec indexes"
    )
)]
pub fn get_node_input_dataframe(
    pipeline: &Pipeline,
    node_n: usize,
) -> Result<SharedDataFrame, ExecutorError> {
    debug_assert!(
        pipeline
            .pipeline
            .iter()
            .all(|node| !node.id.trim().is_empty()),
        "pipeline nodes must have stable non-empty ids"
    );
    let node = pipeline.pipeline.get(node_n).ok_or_else(|| {
        ExecutorError::NodeDependency(format!("Node at index {node_n} not found in pipeline"))
    })?;

    match &node.input_source {
        crate::InputSource::Original => {
            if pipeline.original_df.height() == 0 {
                Err(ExecutorError::DataAccess(
                    "No original DataFrame available".to_string(),
                ))
            } else {
                Ok(pipeline.original_df.clone())
            }
        }
        crate::InputSource::File => {
            if !pipeline.file_loaded || pipeline.original_df.height() == 0 {
                Err(ExecutorError::DataAccess("No file loaded".to_string()))
            } else {
                Ok(pipeline.original_df.clone())
            }
        }
        crate::InputSource::Node(source_id) => {
            let source_node = pipeline.get_node_by_id(source_id).ok_or_else(|| {
                ExecutorError::NodeDependency("Source node not found".to_string())
            })?;

            if let Some(df) = &source_node.output_df {
                Ok(df.clone())
            } else {
                Err(ExecutorError::NodeDependency(
                    "Source node has no output".to_string(),
                ))
            }
        }
        crate::InputSource::NodeUnmatched(source_id) => {
            let source_node = pipeline.get_node_by_id(source_id).ok_or_else(|| {
                ExecutorError::NodeDependency("Source node not found".to_string())
            })?;

            if let Some(df) = &source_node.split_unmatched_df {
                Ok(df.clone())
            } else {
                Err(ExecutorError::NodeDependency(
                    "Source node has no split unmatched output".to_string(),
                ))
            }
        }
    }
}

/// Get final output from pipeline after execution
pub fn get_final_output(
    pipeline: &Pipeline,
    node_outputs: &HashMap<String, SharedDataFrame>,
    input_df: SharedDataFrame,
) -> Result<SharedDataFrame, ExecutorError> {
    if let Some(last_node) = pipeline.pipeline.last() {
        match node_outputs.get(&last_node.id) {
            Some(df) => Ok(df.clone()),
            None => {
                // If last node has no output, return its input
                if let Some(input_df) = &last_node.input_df {
                    Ok(input_df.clone())
                } else {
                    // Fall back to original input if no node output available
                    Ok(input_df)
                }
            }
        }
    } else {
        // No nodes in pipeline, return original input
        Ok(input_df)
    }
}

/// Validate that all node input sources exist
pub fn validate_node_dependencies(pipeline: &Pipeline) -> Result<(), ExecutorError> {
    // Pre-allocate with known capacity (pipeline.len())
    let available_nodes: Vec<String> = pipeline
        .pipeline
        .iter()
        .map(|node| node.id.clone())
        .collect();

    for node in &pipeline.pipeline {
        super::validate_node_input_source(node, &available_nodes)?;
    }

    Ok(())
}

/// Finalize execution tracking
pub fn finalize_execution(memory_tracker: &mut Option<PipelineMemoryTracker>) {
    if let Some(ref mut tracker) = memory_tracker {
        tracker.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::executor::ExecutionOptions;
    use chrono::TimeZone;
    use polars::prelude::*;
    use seaglass_types::parsed::TransformationType;
    use seaglass_types::pipeline::Transformation;

    fn fixed_timestamp(year: i32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(year, 1, 2, 3, 4, 5)
            .single()
            .expect("fixed timestamp should be valid")
    }

    fn sql_now_pipeline() -> Pipeline {
        let mut pipeline = Pipeline::new();
        pipeline.original_df = df!("value" => [1i64])
            .expect("input DataFrame should build")
            .into();

        let mut node = Node::new("sql_now", "SQL now");
        node.transformations.push(Transformation {
            type_name: TransformationType::SqlQuery,
            enabled: true,
            params: Some(HashMap::from([
                (
                    "query".to_string(),
                    "SELECT value, NOW() AS execution_time FROM input".to_string(),
                ),
                ("table_name".to_string(), "input".to_string()),
            ])),
            ..Default::default()
        });
        pipeline.pipeline = vec![node];
        pipeline
    }

    fn run_dag_sql_now(execution_timestamp: DateTime<Utc>) -> String {
        let mut pipeline = sql_now_pipeline();
        let mut node_outputs = HashMap::new();
        let cache = CacheCapability::disabled();
        let mut memory_tracker = None;

        execute_nodes_in_order_at(
            &mut pipeline,
            &mut node_outputs,
            &cache,
            &mut memory_tracker,
            &ExecutionOptions::default(),
            execution_timestamp,
        )
        .expect("DAG traversal should execute with explicit timestamp");

        pipeline.pipeline[0]
            .output_df
            .as_ref()
            .expect("node output should be stored")
            .column("execution_time")
            .expect("SQL output should contain execution_time")
            .get(0)
            .expect("timestamp cell should exist")
            .to_string()
    }

    #[test]
    fn execute_nodes_in_order_at_uses_supplied_timestamp() {
        let execution_timestamp = fixed_timestamp(2024);

        let first = run_dag_sql_now(execution_timestamp);
        let replay = run_dag_sql_now(execution_timestamp);

        assert_eq!(first, replay);
    }

    #[test]
    fn execute_nodes_in_order_at_does_not_hide_ambient_timestamp() {
        let first = run_dag_sql_now(fixed_timestamp(2024));
        let second = run_dag_sql_now(fixed_timestamp(2025));

        assert_ne!(first, second);
    }
}
