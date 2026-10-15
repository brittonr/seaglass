//! Parallel scheduling support for pipeline DAG groups.
//!
//! This module exposes parallel planning metadata, scheduler utilities, and
//! progress hooks. Node semantics stay in the unified orchestrator.

use crate::Pipeline;
use seaglass_types::pipeline::Node;
use tracing::{debug, info};

#[cfg(not(target_arch = "wasm32"))]
#[allow(unused_imports)]
use rayon::prelude::*;

pub mod scheduler;

// Re-export PipelineDag (formerly DependencyGraph) from the top-level dag module
pub use crate::dag::{NodeGroup, PipelineDag};
/// Backward compatibility alias
pub type DependencyGraph = PipelineDag;
pub use scheduler::ExecutionScheduler;

/// Configuration for parallel execution
#[derive(Debug, Clone)]
pub struct ParallelConfig {
    /// Maximum number of parallel threads
    pub max_threads: Option<u32>,
    /// Enable parallel execution
    pub enabled: bool,
    /// Minimum node count to trigger parallel execution
    pub min_nodes_for_parallel: u32,
    /// Enable work stealing between threads
    pub work_stealing: bool,
}

impl Default for ParallelConfig {
    fn default() -> Self {
        Self {
            max_threads: None, // Use rayon's default (number of CPU cores)
            enabled: cfg!(not(target_arch = "wasm32")),
            min_nodes_for_parallel: 3,
            work_stealing: true,
        }
    }
}

/// Check if nodes can be executed in parallel
pub fn can_parallelize(nodes: &[Node]) -> bool {
    cfg!(not(target_arch = "wasm32")) && nodes.len() >= 2
}

/// Analyze pipeline for parallel execution opportunities
pub fn analyze_parallelism(pipeline: &Pipeline) -> ParallelismAnalysis {
    let graph = DependencyGraph::from_pipeline(pipeline);
    let groups = graph.get_parallel_groups();

    ParallelismAnalysis {
        total_nodes: pipeline.pipeline.len() as u32,
        parallel_groups: groups.len() as u32,
        max_parallel_width: groups.iter().map(|g| g.node_ids.len()).max().unwrap_or(0) as u32,
        estimated_speedup: estimate_speedup(&groups),
    }
}

/// Analysis result for parallel execution opportunities
#[derive(Debug, Clone)]
pub struct ParallelismAnalysis {
    pub total_nodes: u32,
    pub parallel_groups: u32,
    pub max_parallel_width: u32,
    pub estimated_speedup: f64,
}

impl ParallelismAnalysis {
    pub fn summary(&self) -> String {
        format!(
            "Parallel Execution Analysis:\n  Total nodes: {}\n  Parallel groups: {}\n  Max parallel width: {}\n  Estimated speedup: {:.2}x",
            self.total_nodes,
            self.parallel_groups,
            self.max_parallel_width,
            self.estimated_speedup
        )
    }
}

/// Estimate potential speedup from parallel execution
fn estimate_speedup(groups: &[NodeGroup]) -> f64 {
    if groups.is_empty() {
        return 1.0;
    }

    // Amdahl's law approximation
    let parallel_fraction: f64 = groups
        .iter()
        .filter(|g| g.node_ids.len() > 1)
        .map(|g| g.node_ids.len() as f64)
        .sum::<f64>()
        / groups.iter().map(|g| g.node_ids.len() as f64).sum::<f64>();

    let num_cores = num_cpus::get() as f64;

    // Speedup = 1 / ((1 - P) + P/N)
    // Where P is parallel fraction and N is number of cores
    1.0 / ((1.0 - parallel_fraction) + parallel_fraction / num_cores)
}

/// Progress tracking for parallel execution
pub trait ParallelProgress: Send + Sync {
    fn on_node_start(&self, node_id: &str, group_index: usize);
    fn on_node_complete(&self, node_id: &str, group_index: usize);
    fn on_group_complete(&self, group_index: usize, total_groups: usize);
}

/// Imperative shell: default console progress reporter (logging is its purpose).
pub struct ConsoleProgressReporter;

impl ParallelProgress for ConsoleProgressReporter {
    fn on_node_start(&self, node_id: &str, group_index: usize) {
        debug!(
            "Starting node {} in parallel group {}",
            node_id, group_index
        );
    }

    fn on_node_complete(&self, node_id: &str, group_index: usize) {
        debug!(
            "Completed node {} in parallel group {}",
            node_id, group_index
        );
    }

    fn on_group_complete(&self, group_index: usize, total_groups: usize) {
        info!(
            "Completed parallel group {}/{}",
            group_index.saturating_add(1),
            total_groups
        );
    }
}

// Re-export num_cpus for convenience
pub use num_cpus;
