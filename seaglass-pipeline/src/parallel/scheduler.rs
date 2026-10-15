//! Execution scheduler for parallel pipeline processing
//!
//! This module manages the scheduling and coordination of parallel node execution.

use crate::executor::ExecutorError;
use crate::schema::{Node, Pipeline};
use crate::InputSource;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use std::collections::HashMap;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Mutex;
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use tracing::{error, info};

use super::{NodeGroup, ParallelConfig, ParallelProgress};

/// Result from executing a node
#[derive(Clone)]
pub struct NodeExecutionResult {
    pub node_id: String,
    pub output: SharedDataFrame,
    pub success: bool,
    pub error: Option<String>,
    /// Processing time for this node
    pub processing_time: Duration,
}

/// Scheduler for coordinating parallel execution
pub struct ExecutionScheduler {
    #[allow(dead_code)]
    config: ParallelConfig,
    progress: Arc<dyn ParallelProgress>,
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(tigerstyle::ambient_clock, reason = "parallel scheduler timing read")
)]
fn node_start_time() -> web_time::Instant {
    web_time::Instant::now()
}

impl ExecutionScheduler {
    pub fn new(config: ParallelConfig) -> Self {
        Self {
            config,
            progress: Arc::new(super::ConsoleProgressReporter),
        }
    }

    pub fn with_progress(mut self, progress: Arc<dyn ParallelProgress>) -> Self {
        self.progress = progress;
        self
    }

    /// Execute a group of nodes in parallel
    #[cfg(not(target_arch = "wasm32"))]
    pub fn execute_parallel_group(
        &self,
        group: &NodeGroup,
        pipeline: &Pipeline,
        node_outputs: &HashMap<String, SharedDataFrame>,
        execute_fn: impl Fn(&Node, SharedDataFrame) -> Result<SharedDataFrame, ExecutorError>
            + Send
            + Sync,
    ) -> Result<Vec<NodeExecutionResult>, ExecutorError> {
        #[allow(unused_imports)]
        use rayon::prelude::*;

        if !group.can_parallelize || group.node_ids.len() == 1 {
            // Execute sequentially if group cannot be parallelized
            return self.execute_sequential_group(group, pipeline, node_outputs, execute_fn);
        }

        info!("Executing {} nodes in parallel", group.node_ids.len());

        // Set up thread pool if max_threads is specified
        let pool = if let Some(max_threads) = self.config.max_threads {
            let max_threads = usize::try_from(max_threads).map_err(|_| {
                ExecutorError::Configuration("parallel max_threads exceeds usize range".to_string())
            })?;
            rayon::ThreadPoolBuilder::new()
                .num_threads(max_threads)
                .build()
                .map_err(|e| {
                    ExecutorError::Configuration(format!("Failed to create thread pool: {e}"))
                })?
        } else {
            // Use global thread pool
            return self.execute_with_global_pool(group, pipeline, node_outputs, execute_fn);
        };

        // Execute with custom thread pool
        pool.install(|| self.execute_with_global_pool(group, pipeline, node_outputs, execute_fn))
    }

    /// Execute a group of nodes in parallel using the global thread pool
    #[cfg(not(target_arch = "wasm32"))]
    fn execute_with_global_pool(
        &self,
        group: &NodeGroup,
        pipeline: &Pipeline,
        node_outputs: &HashMap<String, SharedDataFrame>,
        execute_fn: impl Fn(&Node, SharedDataFrame) -> Result<SharedDataFrame, ExecutorError>
            + Send
            + Sync,
    ) -> Result<Vec<NodeExecutionResult>, ExecutorError> {
        #[allow(unused_imports)]
        use rayon::prelude::*;

        let any_error = Arc::new(Mutex::new(None));

        // Prepare node data for parallel execution
        let nodes_to_execute: Vec<_> = group
            .node_ids
            .iter()
            .filter_map(|node_id| {
                pipeline
                    .pipeline
                    .iter()
                    .find(|n| &n.id == node_id)
                    .and_then(|node| {
                        self.get_node_input(node, node_outputs)
                            .map(|input| (node.clone(), input))
                    })
            })
            .collect();

        let results = Arc::new(Mutex::new(Vec::with_capacity(nodes_to_execute.len())));

        // Execute nodes in parallel
        let results_clone = Arc::clone(&results);
        let any_error_clone = Arc::clone(&any_error);
        let progress = &self.progress;

        nodes_to_execute.par_iter().for_each(|(node, input_df)| {
            progress.on_node_start(&node.id, group.level);

            // Track processing time for memory stats
            // FCIS: timing at shell/I/O boundary — acceptable
            let start_time = node_start_time();

            let result = match execute_fn(node, input_df.clone()) {
                Ok(output) => {
                    let processing_time = start_time.elapsed();
                    NodeExecutionResult {
                        node_id: node.id.clone(),
                        output,
                        success: true,
                        error: None,
                        processing_time,
                    }
                }
                Err(e) => {
                    let processing_time = start_time.elapsed();
                    error!("Error executing node {}: {}", node.id, e);
                    // Tiger Style: Handle lock poisoning instead of panicking
                    if let Ok(mut err_lock) = any_error_clone.lock() {
                        if err_lock.is_none() {
                            *err_lock = Some(e.to_string());
                        }
                    }

                    NodeExecutionResult {
                        node_id: node.id.clone(),
                        output: input_df.clone(),
                        success: false,
                        error: Some(e.to_string()),
                        processing_time,
                    }
                }
            };

            progress.on_node_complete(&node.id, group.level);
            // Tiger Style: Handle lock poisoning instead of panicking
            if let Ok(mut results) = results_clone.lock() {
                results.push(result);
            }
        });

        // Check if any errors occurred
        // Tiger Style: Handle lock poisoning with proper error handling
        let error_opt = any_error
            .lock()
            .map_err(|_| ExecutorError::LockPoisoned("error check lock".to_string()))?
            .take();
        if let Some(error) = error_opt {
            return Err(ExecutorError::PipelineExecution(format!(
                "Parallel execution failed: {error}"
            )));
        }

        // Tiger Style: Handle lock poisoning with proper error handling
        let final_results = results
            .lock()
            .map_err(|_| ExecutorError::LockPoisoned("results lock".to_string()))?
            .clone();
        Ok(final_results)
    }

    /// Execute a group of nodes sequentially (fallback for WASM or single nodes)
    pub fn execute_sequential_group(
        &self,
        group: &NodeGroup,
        pipeline: &Pipeline,
        node_outputs: &HashMap<String, SharedDataFrame>,
        execute_fn: impl Fn(&Node, SharedDataFrame) -> Result<SharedDataFrame, ExecutorError>,
    ) -> Result<Vec<NodeExecutionResult>, ExecutorError> {
        let mut results = Vec::with_capacity(group.node_ids.len());

        for node_id in &group.node_ids {
            if let Some(node) = pipeline.pipeline.iter().find(|n| &n.id == node_id) {
                if let Some(input_df) = self.get_node_input(node, node_outputs) {
                    self.progress.on_node_start(&node.id, group.level);

                    // Track processing time for memory stats
                    // FCIS: timing at shell/I/O boundary — acceptable
                    let start_time = node_start_time();

                    match execute_fn(node, input_df.clone()) {
                        Ok(output) => {
                            let processing_time = start_time.elapsed();
                            results.push(NodeExecutionResult {
                                node_id: node.id.clone(),
                                output,
                                success: true,
                                error: None,
                                processing_time,
                            });
                        }
                        Err(e) => {
                            return Err(e);
                        }
                    }

                    self.progress.on_node_complete(&node.id, group.level);
                }
            }
        }

        Ok(results)
    }

    /// Get input DataFrame for a node
    fn get_node_input(
        &self,
        node: &Node,
        node_outputs: &HashMap<String, SharedDataFrame>,
    ) -> Option<SharedDataFrame> {
        match &node.input_source {
            InputSource::File => node_outputs.get("file").cloned(),
            InputSource::Original => node_outputs.get("original").cloned(),
            InputSource::Node(input_id) => node_outputs.get(input_id).cloned(),
            InputSource::NodeUnmatched(input_id) => {
                // For unmatched branch, we need to find the source node's split output
                // In the parallel context, the unmatched output would need to be stored
                // separately. For now, fall back to looking up by id.
                node_outputs.get(&format!("{input_id}:unmatched")).cloned()
            }
        }
    }

    /// Execute nodes with WASM compatibility
    #[cfg(target_arch = "wasm32")]
    pub fn execute_parallel_group(
        &self,
        group: &NodeGroup,
        pipeline: &Pipeline,
        node_outputs: &HashMap<String, SharedDataFrame>,
        execute_fn: impl Fn(&Node, SharedDataFrame) -> Result<SharedDataFrame, ExecutorError>,
    ) -> Result<Vec<NodeExecutionResult>, ExecutorError> {
        // On WASM, always execute sequentially
        self.execute_sequential_group(group, pipeline, node_outputs, execute_fn)
    }
}

/// Batch processor for very large node groups
pub struct BatchProcessor {
    batch_size: usize,
}

impl BatchProcessor {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "batch size feeds slice chunking APIs"
        )
    )]
    pub fn new(batch_size: usize) -> Self {
        Self { batch_size }
    }

    /// Process a large group in batches
    pub fn process_in_batches<T, F, R>(
        &self,
        items: Vec<T>,
        process_fn: F,
    ) -> Result<Vec<R>, ExecutorError>
    where
        T: Send + Sync + Clone,
        R: Send + Sync,
        F: Fn(Vec<T>) -> Result<Vec<R>, ExecutorError> + Send + Sync,
    {
        if items.is_empty() {
            return Ok(Vec::new());
        }

        let mut all_results = Vec::with_capacity(items.len());

        for batch in items.chunks(self.batch_size) {
            let batch_results = process_fn(batch.to_vec())?;
            all_results.extend(batch_results);
        }

        Ok(all_results)
    }
}
