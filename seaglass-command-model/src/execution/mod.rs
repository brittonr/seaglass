//! Deterministic command plans and the selected runtime execution port.

mod clock;
mod mapping_source;

pub use clock::node_reads_clock;
pub use mapping_source::{mapping_file_reference, MappingSourceError};

use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::transformation::additional_table_node_ids;
use seaglass_types::pipeline::{InputSource, Node, NodeRunInputs, NodeRunStamp, Pipeline};
use seaglass_types::shared_df::SharedDataFrame;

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
    pub join_node_id: Option<String>,
    pub additional_table_node_ids: Vec<String>,
}

impl PlannedNode {
    /// First failed source, including SQL tables that are not the primary input.
    pub fn failed_dependency<'a>(&'a self, failed_node_ids: &[String]) -> Option<&'a str> {
        self.input_node_id
            .as_deref()
            .into_iter()
            .chain(self.join_node_id.as_deref())
            .chain(self.additional_table_node_ids.iter().map(String::as_str))
            .find(|id| failed_node_ids.iter().any(|failed| failed == id))
    }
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
            join_node_id: node
                .join_source
                .as_ref()
                .filter(|_| node.has_enabled_join())
                .and_then(InputSource::get_node_id)
                .map(str::to_string),
            additional_table_node_ids: node
                .transformations
                .iter()
                .filter(|transformation| {
                    transformation.enabled
                        && transformation.type_name == TransformationType::SqlQuery
                })
                .filter_map(|transformation| {
                    additional_table_node_ids(transformation, "additional_tables")
                })
                .flatten()
                .collect(),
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

/// Input frames a planned node consumes, resolved right before it executes.
///
/// Holding the shared pointers (a reference-count increment, no data copy)
/// pins the exact allocations the execution saw until its stamp is recorded.
#[derive(Debug, Clone, Default)]
pub struct NodeInputFrames {
    primary: Option<SharedDataFrame>,
    join: Option<SharedDataFrame>,
    additional_tables: Vec<Option<SharedDataFrame>>,
}

impl NodeInputFrames {
    /// Resolve the frames the planned node would consume from current state.
    pub fn resolve(pipeline: &Pipeline, planned: &PlannedNode) -> Self {
        debug_assert!(!planned.node_id.is_empty());
        let Some(node) = planned_node(pipeline, planned) else {
            return Self::default();
        };
        Self {
            primary: source_frame(pipeline, Some(&node.input_source)).cloned(),
            join: source_frame(
                pipeline,
                node.join_source.as_ref().filter(|_| node.has_enabled_join()),
            )
            .cloned(),
            additional_tables: planned
                .additional_table_node_ids
                .iter()
                .map(|id| {
                    pipeline
                        .get_node_by_id(id)
                        .and_then(|source| source.output_df.clone())
                })
                .collect(),
        }
    }

    fn run_inputs(&self) -> NodeRunInputs<'_> {
        NodeRunInputs {
            primary: self.primary.as_ref(),
            join: self.join.as_ref(),
            additional_tables: &self.additional_tables,
        }
    }
}

/// Return true when the planned node can reuse its last successful execution.
///
/// Reuse requires a recorded successful run whose configuration still matches
/// the node, whose primary, join, and SQL additional-table frames are the same
/// allocations as `inputs`, and whose output frame the node still holds.
/// Timestamp-dependent nodes, enabled Export nodes, and file-backed Mapping
/// nodes must run each time.
pub fn can_reuse_last_run(
    pipeline: &Pipeline,
    planned: &PlannedNode,
    inputs: &NodeInputFrames,
) -> bool {
    debug_assert!(!planned.node_id.is_empty());
    let Some(node) = planned_node(pipeline, planned) else {
        return false;
    };
    if node_reads_clock(node) || node_has_export_or_file_mapping_dependency(node) {
        return false;
    }
    node.last_run
        .as_ref()
        .is_some_and(|stamp| stamp.is_current(node, inputs.run_inputs()))
}

/// Whether enabled Export publishes an artifact outside the output frame or
/// file-backed Mapping reads bytes not represented by its configured path.
/// This is a pure configuration check, without file I/O or frame hashing;
/// other execution-time dependencies are classified separately.
pub fn node_has_export_or_file_mapping_dependency(node: &Node) -> bool {
    node.transformations.iter().any(|transformation| {
        if !transformation.enabled {
            return false;
        }
        match transformation.type_name {
            seaglass_types::parsed::TransformationType::Export => true,
            seaglass_types::parsed::TransformationType::Mapping => {
                transformation.params.as_ref().is_some_and(|params| {
                    !matches!(
                        mapping_file_reference(transformation.type_name.as_str(), params),
                        Ok(None)
                    )
                })
            }
            _ => false,
        }
    })
}

/// Record a successful execution of the planned node on `inputs`.
pub fn record_successful_run(
    pipeline: &mut Pipeline,
    planned: &PlannedNode,
    inputs: &NodeInputFrames,
) {
    debug_assert!(!planned.node_id.is_empty());
    if let Some(node) = planned_node_mut(pipeline, planned) {
        node.last_run = NodeRunStamp::capture(node, inputs.run_inputs());
    }
}

/// Forget reuse facts of nodes whose last execution did not succeed.
///
/// Call at the start of a run, before execution states reset, so failed,
/// dependency-skipped, interrupted, and never-run nodes always execute.
pub fn forget_unsuccessful_runs(pipeline: &mut Pipeline) {
    for node in &mut pipeline.pipeline {
        if !node.execution_state.is_success() {
            node.last_run = None;
        }
    }
}

fn planned_node<'a>(pipeline: &'a Pipeline, planned: &PlannedNode) -> Option<&'a Node> {
    let storage_index = usize::try_from(planned.node_index).ok()?;
    pipeline
        .pipeline
        .get(storage_index)
        .filter(|node| node.id == planned.node_id)
}

fn planned_node_mut<'a>(pipeline: &'a mut Pipeline, planned: &PlannedNode) -> Option<&'a mut Node> {
    let storage_index = usize::try_from(planned.node_index).ok()?;
    pipeline
        .pipeline
        .get_mut(storage_index)
        .filter(|node| node.id == planned.node_id)
}

fn source_frame<'a>(
    pipeline: &'a Pipeline,
    source: Option<&InputSource>,
) -> Option<&'a SharedDataFrame> {
    match source? {
        InputSource::Original | InputSource::File => Some(&pipeline.original_df),
        InputSource::Node(node_id) => pipeline.get_node_by_id(node_id)?.output_df.as_ref(),
        InputSource::NodeUnmatched(node_id) => {
            let source_node = pipeline.get_node_by_id(node_id)?;
            source_node.split_unmatched_df.as_ref()
        }
    }
}

#[cfg(test)]
mod tests;
