use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use chrono::{DateTime, Utc};
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use web_time::Instant;

use crate::schema::Node;

use super::materialization::{NodeInput, NodeOutput};
use super::node_processor::{NodeProcessor, ProcessingContext};
use super::planner::SchedulerPolicy;
use super::validation::ValidationExecutionPolicy;
use super::ExecutorError;

pub struct PreparedNodeExecution {
    pub node_idx: usize,
    pub node_id: String,
    pub input_hash: Option<u64>,
    pub node: Node,
    pub primary: NodeInput,
    pub join: Option<NodeInput>,
    pub context_outputs: Arc<HashMap<String, SharedDataFrame>>,
    pub(crate) named_source_keys: Arc<Vec<String>>,
    pub now_utc: DateTime<Utc>,
    pub validation_policy: ValidationExecutionPolicy,
    pub(crate) export_effects: Option<Arc<crate::export_effects::ExportEffectLog>>,
    pub(crate) provider_host: Option<seaglass_registry_model::ProviderHostCapability>,
    pub(crate) provider_receipts: Option<Arc<crate::host::first::ProviderReceiptLog>>,
    pub(crate) provider_stream_batch_rows: Option<usize>,
    pub chunk_index: usize,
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

/// Node-execution pool for the most recently requested thread cap. Built once and
/// reused across groups and runs; replaced only when a different cap is requested.
#[cfg(not(target_arch = "wasm32"))]
static SIZED_NODE_POOL: Mutex<Option<(NonZeroUsize, Arc<rayon::ThreadPool>)>> = Mutex::new(None);

pub fn execute_group(
    policy: SchedulerPolicy,
    prepared: Vec<PreparedNodeExecution>,
) -> Result<Vec<ScheduledNodeResult>, ExecutorError> {
    match policy {
        SchedulerPolicy::Parallel {
            max_threads,
            min_group_nodes,
        } if prepared.len() >= min_group_nodes => execute_parallel(prepared, max_threads),
        SchedulerPolicy::Sequential | SchedulerPolicy::Parallel { .. } => {
            execute_sequential(prepared)
        }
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
    max_threads: Option<NonZeroUsize>,
) -> Result<Vec<ScheduledNodeResult>, ExecutorError> {
    use rayon::prelude::*;

    let group_size = prepared.len();
    let run = move || -> Result<Vec<_>, ExecutorError> {
        prepared.into_par_iter().map(execute_single).collect()
    };
    let results = match max_threads {
        Some(threads) => sized_node_pool(pool_threads(threads, group_size))?.install(run),
        None => run(),
    };
    sort_results(results?)
}

/// Cap a requested pool by the group size: more workers than nodes cannot run more work,
/// and a huge `--parallel-threads` would ask rayon to spawn that many OS threads.
#[cfg(not(target_arch = "wasm32"))]
fn pool_threads(max_threads: NonZeroUsize, node_count: usize) -> NonZeroUsize {
    NonZeroUsize::new(max_threads.get().min(node_count)).unwrap_or(max_threads)
}

#[cfg(target_arch = "wasm32")]
fn execute_parallel(
    prepared: Vec<PreparedNodeExecution>,
    _max_threads: Option<NonZeroUsize>,
) -> Result<Vec<ScheduledNodeResult>, ExecutorError> {
    execute_sequential(prepared)
}

/// Imperative shell: return the shared node pool for `threads`, building it on first use.
#[cfg(not(target_arch = "wasm32"))]
fn sized_node_pool(threads: NonZeroUsize) -> Result<Arc<rayon::ThreadPool>, ExecutorError> {
    let mut slot = SIZED_NODE_POOL
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some((cached_threads, pool)) = slot.as_ref() {
        if *cached_threads == threads {
            return Ok(Arc::clone(pool));
        }
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads.get())
        .thread_name(|index| format!("seaglass-node-{index}"))
        .build()
        .map(Arc::new)
        .map_err(|error| {
            ExecutorError::Configuration(format!("failed to build parallel thread pool: {error}"))
        })?;
    debug_assert_eq!(pool.current_num_threads(), threads.get());
    *slot = Some((threads, Arc::clone(&pool)));
    Ok(pool)
}

fn execute_single(item: PreparedNodeExecution) -> Result<ScheduledNodeResult, ExecutorError> {
    let start = scheduled_node_start_time();
    debug_assert!(
        !item.node_id.is_empty(),
        "scheduled node id must not be empty"
    );
    let ctx = ProcessingContext {
        node_outputs: item.context_outputs,
        named_source_keys: item.named_source_keys,
        now_utc: item.now_utc,
        validation_policy: item.validation_policy,
        export_effects: item.export_effects,
        provider_host: item.provider_host,
        provider_receipts: item.provider_receipts,
        provider_stream_batch_rows: item.provider_stream_batch_rows,
        chunk_index: item.chunk_index,
        node_index: item.node_idx,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_node_pool_never_outgrows_its_group() {
        let huge = NonZeroUsize::new(u32::MAX as usize).expect("u32::MAX is nonzero");
        assert_eq!(pool_threads(huge, 4).get(), 4);
        assert_eq!(pool_threads(huge, 100).get(), 100);

        let small = NonZeroUsize::new(2).expect("2 is nonzero");
        assert_eq!(pool_threads(small, 8).get(), 2);

        // An empty group never reaches the pool; do not turn the request into zero.
        assert_eq!(pool_threads(huge, 0).get(), u32::MAX as usize);
    }
}
