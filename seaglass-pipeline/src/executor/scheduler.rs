use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use web_time::Instant;

use crate::schema::Node;

use super::ExecutorError;
use super::materialization::{NodeInput, NodeOutput};
use super::node_processor::{NodeProcessor, ProcessingContext};
use super::planner::SchedulerPolicy;
use super::validation::ValidationExecutionPolicy;

pub struct PreparedNodeExecution {
    pub node_idx: usize,
    pub node_id: String,
    pub input_hash: Option<u64>,
    pub node: Node,
    pub primary: NodeInput,
    pub join: Option<NodeInput>,
    pub context_outputs: Arc<HashMap<String, SharedDataFrame>>,
    pub now_utc: DateTime<Utc>,
    pub validation_policy: ValidationExecutionPolicy,
    pub is_join_source: bool,
}

pub struct ScheduledNodeResult {
    pub node_idx: usize,
    pub node_id: String,
    pub input_hash: Option<u64>,
    pub output: NodeOutput,
    pub processing_time: Duration,
    pub is_join_source: bool,
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(tigerstyle::ambient_clock, reason = "scheduled node timing read")
)]
fn scheduled_node_start_time() -> Instant {
    Instant::now()
}

pub fn execute_group(
    policy: SchedulerPolicy,
    prepared: Vec<PreparedNodeExecution>,
) -> Result<Vec<ScheduledNodeResult>, ExecutorError> {
    match policy {
        SchedulerPolicy::Sequential => execute_sequential(prepared),
        SchedulerPolicy::Parallel => execute_parallel(prepared),
    }
}

fn execute_sequential(
    prepared: Vec<PreparedNodeExecution>,
) -> Result<Vec<ScheduledNodeResult>, ExecutorError> {
    let mut results = Vec::with_capacity(prepared.len());
    for item in prepared {
        results.push(execute_single(item)?);
    }
    sort_results(results)
}

#[cfg(not(target_arch = "wasm32"))]
fn execute_parallel(
    prepared: Vec<PreparedNodeExecution>,
) -> Result<Vec<ScheduledNodeResult>, ExecutorError> {
    use rayon::prelude::*;

    let results: Result<Vec<_>, _> = prepared.into_par_iter().map(execute_single).collect();
    sort_results(results?)
}

#[cfg(target_arch = "wasm32")]
fn execute_parallel(
    prepared: Vec<PreparedNodeExecution>,
) -> Result<Vec<ScheduledNodeResult>, ExecutorError> {
    execute_sequential(prepared)
}

fn execute_single(item: PreparedNodeExecution) -> Result<ScheduledNodeResult, ExecutorError> {
    let start = scheduled_node_start_time();
    debug_assert!(
        !item.node_id.is_empty(),
        "scheduled node id must not be empty"
    );
    let ctx = ProcessingContext {
        node_outputs: item.context_outputs,
        now_utc: item.now_utc,
        validation_policy: item.validation_policy,
    };
    let output = NodeProcessor::process(&item.node, item.primary, item.join, &ctx)?;
    Ok(ScheduledNodeResult {
        node_idx: item.node_idx,
        node_id: item.node_id,
        input_hash: item.input_hash,
        output,
        processing_time: start.elapsed(),
        is_join_source: item.is_join_source,
    })
}

fn sort_results(
    mut results: Vec<ScheduledNodeResult>,
) -> Result<Vec<ScheduledNodeResult>, ExecutorError> {
    results.sort_by_key(|result| result.node_idx);
    Ok(results)
}
