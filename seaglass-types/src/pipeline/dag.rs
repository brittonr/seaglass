//! Pipeline DAG — compatibility adapter over the generic execution-graph core.
//!
//! Provides topological sort, cycle detection, parallel group computation,
//! and dependency/dependent queries. Used by the sequential executor,
//! parallel executor, and pipeline validation.
//!
//! r[impl pipeline-execution.generic-execution-graph-core]
//! r[impl pipeline-execution.generic-execution-graph-core.scenario.deterministic-plan]
//! r[impl pipeline-execution.generic-execution-graph-core.scenario.invalid-graph]
//! r[impl pipeline-execution.generic-execution-graph-core.scenario.lifecycle]
//! r[impl pipeline-execution.generic-execution-graph-core.scenario.seaglass-adapter]
//! r[impl pipeline-execution.radicle-execution-graph-source.compatibility]
//! r[impl pipeline-execution.radicle-execution-graph-source.compatibility.scenario.agree]

use crate::pipeline::input_source::InputSource;
use crate::pipeline::transformation::additional_table_node_ids;
use crate::parsed::TransformationType;
use crate::pipeline::{Node, Pipeline};
use seaglass_execution_graph::{
    admit_graph, would_create_cycle, ExecutionEdge, ExecutionGraph, ExecutionNode,
    GraphDiagnosticCode,
};
use std::collections::BTreeSet;

const MIN_PARALLEL_NODE_COUNT: usize = 2;

/// Dependency graph for pipeline nodes.
///
/// Construct via `from_pipeline` or `from_nodes`, then query for
/// topological order, parallel groups, or dependency relationships.
pub struct PipelineDag {
    graph: ExecutionGraph,
}

impl PipelineDag {
    /// Build a dependency graph from a node slice.
    pub fn from_nodes(nodes: &[Node]) -> Self {
        Self {
            graph: execution_graph_from_nodes(nodes, &[]),
        }
    }

    /// Build a dependency graph from a pipeline.
    pub fn from_pipeline(pipeline: &Pipeline) -> Self {
        Self::from_nodes(&pipeline.pipeline)
    }

    /// Build a graph with supplemental source-to-target edges supplied by the planner.
    ///
    /// Built-in SQL edges are included by `from_nodes`; capability-declared
    /// dependencies of other transformations can be supplied here.
    pub fn from_pipeline_with_dependencies(
        pipeline: &Pipeline,
        dependencies: &[(String, String)],
    ) -> Self {
        Self {
            graph: execution_graph_from_nodes(&pipeline.pipeline, dependencies),
        }
    }

    /// Get groups of nodes that can be executed in parallel.
    pub fn get_parallel_groups(&self) -> Vec<NodeGroup> {
        let Ok(plan) = admit_graph(&self.graph) else {
            return Vec::new();
        };
        plan.parallel_groups()
            .into_iter()
            .map(|group| NodeGroup {
                can_parallelize: group.node_ids.len() >= MIN_PARALLEL_NODE_COUNT,
                node_ids: group.node_ids,
                level: match usize::try_from(group.level) {
                    Ok(level) => level,
                    Err(_) => usize::MAX,
                },
            })
            .collect()
    }

    /// Check if the graph has cycles.
    pub fn has_cycles(&self) -> bool {
        admit_graph(&self.graph).is_err_and(|diagnostics| {
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == GraphDiagnosticCode::CycleDetected)
        })
    }

    /// Get topological ordering of nodes.
    pub fn topological_sort(&self) -> Result<Vec<String>, String> {
        admit_graph(&self.graph)
            .map(|plan| plan.topological_order)
            .map_err(|diagnostics| {
                diagnostics.first().map_or_else(
                    || "Pipeline contains invalid dependencies".to_string(),
                    ToString::to_string,
                )
            })
    }

    /// Get direct dependencies of a node.
    pub fn get_dependencies(&self, node_id: &str) -> Vec<String> {
        match admit_graph(&self.graph) {
            Ok(plan) => plan.dependencies(node_id),
            Err(_) => Vec::new(),
        }
    }

    /// Get nodes that depend on this node.
    pub fn get_dependents(&self, node_id: &str) -> Vec<String> {
        match admit_graph(&self.graph) {
            Ok(plan) => plan.dependents(node_id),
            Err(_) => Vec::new(),
        }
    }
}

/// A group of nodes that can be executed together.
#[derive(Debug, Clone)]
pub struct NodeGroup {
    pub node_ids: Vec<String>,
    pub level: usize,
    pub can_parallelize: bool,
}

impl NodeGroup {
    /// Split this group into batches for execution.
    pub fn into_batches(self, items_per_batch: u32) -> Vec<Vec<String>> {
        if items_per_batch == 0 || !self.can_parallelize {
            return vec![self.node_ids];
        }

        let batch_len = match usize::try_from(items_per_batch) {
            Ok(value) => value,
            Err(_) => usize::MAX,
        };

        self.node_ids
            .chunks(batch_len)
            .map(<[String]>::to_vec)
            .collect()
    }
}

/// Compute a topological ordering of nodes.
///
/// Convenience free function wrapping `PipelineDag::topological_sort()`.
pub fn topological_order(nodes: &[Node]) -> Result<Vec<String>, String> {
    PipelineDag::from_nodes(nodes).topological_sort()
}

/// Check if adding an edge from `from_id` to `to_id` would create a cycle.
pub fn has_cycle(nodes: &[Node], from_id: impl AsRef<str>, to_id: impl AsRef<str>) -> bool {
    let from_id = from_id.as_ref();
    let to_id = to_id.as_ref();

    debug_assert!(!from_id.is_empty(), "from_id must not be empty");
    debug_assert!(!to_id.is_empty(), "to_id must not be empty");

    would_create_cycle(&execution_graph_from_nodes(nodes, &[]), from_id, to_id)
}

fn execution_graph_from_nodes(nodes: &[Node], dependencies: &[(String, String)]) -> ExecutionGraph {
    let node_ids = nodes
        .iter()
        .map(|node| node.id.to_string())
        .collect::<BTreeSet<_>>();
    let graph_nodes = node_ids
        .iter()
        .cloned()
        .map(ExecutionNode::new)
        .collect::<Vec<_>>();
    let mut edges = BTreeSet::new();

    for node in nodes {
        add_input_edge(&node_ids, &mut edges, &node.id, &node.input_source);
        if let Some(join_source) = node.join_source.as_ref().filter(|_| node.has_enabled_join()) {
            add_input_edge(&node_ids, &mut edges, &node.id, join_source);
        }
        for transformation in &node.transformations {
            if !transformation.enabled || transformation.type_name != TransformationType::SqlQuery {
                continue;
            }
            if let Some(sources) = additional_table_node_ids(transformation, "additional_tables") {
                for source in sources {
                    if node_ids.contains(&source) {
                        edges.insert((source, node.id.to_string()));
                    }
                }
            }
        }
    }
    for (source, target) in dependencies {
        if node_ids.contains(source) && node_ids.contains(target) {
            edges.insert((source.clone(), target.clone()));
        }
    }

    ExecutionGraph::new(
        graph_nodes,
        edges
            .into_iter()
            .map(|(source, target)| ExecutionEdge::new(source, target))
            .collect(),
    )
}

fn add_input_edge(
    node_ids: &BTreeSet<String>,
    edges: &mut BTreeSet<(String, String)>,
    target: &str,
    input_source: &InputSource,
) {
    let Some(source) = input_source.get_node_id() else {
        return;
    };
    if node_ids.contains(source) && node_ids.contains(target) {
        edges.insert((source.to_string(), target.to_string()));
    }
}
