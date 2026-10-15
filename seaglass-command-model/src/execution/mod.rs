//! Deterministic command plans and the selected runtime execution port.

/// Request for one prepared node execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeRequest {
    pub node_id: String,
    pub node_index: u32,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

/// Application-owned result facts for one node execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeResult {
    pub node_id: String,
    pub output_changed: bool,
}

/// Runtime capability selected by an outward shell.
pub trait Port: std::fmt::Debug + Send + Sync {
    fn initialize(&mut self) -> Result<(), Error>;

    fn execute_node(
        &mut self,
        state: &mut dyn crate::StateAccess,
        request: &NodeRequest,
    ) -> Result<NodeResult, Error>;
}

/// Runtime failure without executor or vendor types.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("execution adapter initialization failed: {reason}")]
    Initialization { reason: String },
    #[error("node execution failed for {node_id}: {reason}")]
    Node { node_id: String, reason: String },
}

/// One node in a deterministic pipeline run plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedNode {
    pub node_id: String,
    pub node_index: u32,
    pub input_node_id: Option<String>,
}

/// Deterministic topological run plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunPlan {
    pub nodes: Vec<PlannedNode>,
}

/// Pure plan rejection before runtime effects.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    #[error("No data loaded — load a file before running the pipeline")]
    NoData,
    #[error("Pipeline has no nodes")]
    EmptyPipeline,
    #[error("Pipeline contains circular dependencies")]
    Cycle,
    #[error("planned node is missing from the pipeline: {node_id}")]
    MissingNode { node_id: String },
    #[error("node index does not fit the runtime boundary: {node_id}")]
    IndexOverflow { node_id: String },
    #[error("Node index {node_index} out of bounds (pipeline has {node_count} nodes)")]
    StaleIndex { node_index: u64, node_count: u64 },
    #[error("Node ID mismatch - pipeline may have changed")]
    NodeIdMismatch,
}

/// Build a deterministic pipeline run plan without runtime calls.
pub fn prepare_run(pipeline: &seaglass_types::pipeline::Pipeline) -> Result<RunPlan, PlanError> {
    debug_assert!(pipeline.pipeline.iter().all(|node| !node.id.is_empty()));
    debug_assert!(pipeline.pipeline.iter().all(|node| !node.id.contains('\0')));
    if !pipeline.file_loaded {
        return Err(PlanError::NoData);
    }
    if pipeline.pipeline.is_empty() {
        return Err(PlanError::EmptyPipeline);
    }

    let dag = seaglass_types::pipeline::dag::PipelineDag::from_nodes(&pipeline.pipeline);
    let ordered_ids = dag.topological_sort().map_err(|_| PlanError::Cycle)?;
    let mut nodes = Vec::with_capacity(ordered_ids.len());
    for node_id in ordered_ids {
        let public_index =
            pipeline
                .find_node_index(&node_id)
                .ok_or_else(|| PlanError::MissingNode {
                    node_id: node_id.clone(),
                })?;
        let storage_index =
            usize::try_from(public_index).map_err(|_| PlanError::IndexOverflow {
                node_id: node_id.clone(),
            })?;
        let node = pipeline
            .pipeline
            .get(storage_index)
            .ok_or_else(|| PlanError::MissingNode {
                node_id: node_id.clone(),
            })?;
        let node_index = u32::try_from(storage_index).map_err(|_| PlanError::IndexOverflow {
            node_id: node_id.clone(),
        })?;
        nodes.push(PlannedNode {
            node_id,
            node_index,
            input_node_id: node.input_source.get_node_id().map(str::to_string),
        });
    }
    debug_assert_eq!(nodes.len(), pipeline.pipeline.len());
    Ok(RunPlan { nodes })
}

/// Validate a captured node identity before invoking the runtime port.
pub fn prepare_node(
    pipeline: &seaglass_types::pipeline::Pipeline,
    node_index: u64,
    node_id: &str,
    timestamp: chrono::DateTime<chrono::Utc>,
) -> Result<NodeRequest, PlanError> {
    debug_assert!(!node_id.is_empty());
    debug_assert!(!node_id.contains('\0'));
    let node_count =
        u64::try_from(pipeline.pipeline.len()).map_err(|_| PlanError::IndexOverflow {
            node_id: node_id.to_string(),
        })?;
    let storage_index = usize::try_from(node_index).map_err(|_| PlanError::StaleIndex {
        node_index,
        node_count,
    })?;
    let node = pipeline
        .pipeline
        .get(storage_index)
        .ok_or(PlanError::StaleIndex {
            node_index,
            node_count,
        })?;
    if node.id != node_id {
        return Err(PlanError::NodeIdMismatch);
    }
    let node_index = u32::try_from(storage_index).map_err(|_| PlanError::IndexOverflow {
        node_id: node_id.to_string(),
    })?;
    Ok(NodeRequest {
        node_id: node_id.to_string(),
        node_index,
        timestamp,
    })
}

/// Return true when the planned dependency is already failed.
pub fn dependency_failed(failed_node_ids: &[String], dependency: Option<&str>) -> bool {
    dependency.is_some_and(|dependency| failed_node_ids.iter().any(|failed| failed == dependency))
}

#[cfg(test)]
mod tests;
