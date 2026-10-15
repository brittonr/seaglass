//! Editor graph wrapper around the alloc-only kernel graph.
//!
//! Pure graph logic now lives in `seaglass-kernel`. This shell-facing wrapper
//! preserves existing `seaglass-types` paths and adds the pipeline-wrapper
//! bridge needed by document and UI code.

use crate::pipeline::pipeline::Pipeline;
use serde::{Deserialize, Serialize};

pub use seaglass_kernel::editor::{
    Edge, EditorNode, GraphError, Port, PortDirection, PortId, PortSpec,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EditorGraph(seaglass_kernel::editor::EditorGraph);

impl EditorGraph {
    /// Create an empty editor graph.
    pub fn new() -> Self {
        Self(seaglass_kernel::editor::EditorGraph::new())
    }

    /// Set a custom compatibility function.
    pub fn set_compatibility(&mut self, compatibility: seaglass_kernel::editor::CompatibilityFn) {
        self.0.set_compatibility(compatibility);
    }

    /// Add a node with the given ID, label, input port specs, and output port specs.
    pub fn add_node(
        &mut self,
        node_id: impl Into<String>,
        label: impl Into<String>,
        inputs: &[PortSpec],
        outputs: &[PortSpec],
    ) -> Result<String, GraphError> {
        self.0.add_node(node_id, label, inputs, outputs)
    }

    /// Remove a node and all connected edges.
    pub fn remove_node(&mut self, node_id: &str) -> Result<(), GraphError> {
        self.0.remove_node(node_id)
    }

    /// Add a directed edge.
    pub fn add_edge(&mut self, source: PortId, target: PortId) -> Result<(), GraphError> {
        self.0.add_edge(source, target)
    }

    /// Remove a directed edge.
    pub fn remove_edge(&mut self, source: PortId, target: PortId) -> Result<(), GraphError> {
        self.0.remove_edge(source, target)
    }

    /// Iterate over all nodes.
    pub fn nodes(&self) -> impl Iterator<Item = &EditorNode> {
        self.0.nodes()
    }

    /// Get a node by ID.
    pub fn node(&self, node_id: &str) -> Option<&EditorNode> {
        self.0.node(node_id)
    }

    /// Get a mutable node by ID.
    pub fn node_mut(&mut self, node_id: &str) -> Option<&mut EditorNode> {
        self.0.node_mut(node_id)
    }

    /// Iterate over all edges.
    pub fn edges(&self) -> &[Edge] {
        self.0.edges()
    }

    /// Get all edges connected to a node.
    pub fn edges_for_node(&self, node_id: &str) -> Vec<&Edge> {
        self.0.edges_for_node(node_id)
    }

    /// Find a port by ID across all nodes.
    pub fn port(&self, port_id: PortId) -> Option<&Port> {
        self.0.port(port_id)
    }

    /// Find which node owns a port.
    pub fn port_owner(&self, port_id: PortId) -> Option<&str> {
        self.0.port_owner(port_id)
    }

    /// Number of nodes.
    pub fn node_count(&self) -> u64 {
        self.0.node_count()
    }

    /// Number of edges.
    pub fn edge_count(&self) -> u64 {
        self.0.edge_count()
    }

    /// Collect all node IDs, sorted alphabetically.
    pub fn node_ids(&self) -> Vec<String> {
        self.0.node_ids()
    }

    /// Restore the port ID counter after deserialization by scanning existing IDs.
    pub fn restore_id_counters(&mut self) {
        self.0.restore_id_counters();
    }

    /// Deserialize from JSON and restore internal state.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        let mut graph: Self = serde_json::from_str(json)?;
        graph.restore_id_counters();
        Ok(graph)
    }

    /// Build an editor graph from a pipeline wrapper by projecting its durable spec.
    pub fn from_pipeline(pipeline: &Pipeline) -> Self {
        let kernel_spec = pipeline.durable_spec();
        Self(seaglass_kernel::editor::EditorGraph::from_pipeline_spec(
            &kernel_spec,
        ))
    }
}
