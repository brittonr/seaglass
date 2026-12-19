//! Editor graph wrapper around the alloc-only kernel graph.
//!
//! Pure graph logic now lives in `seaglass-kernel`. This shell-facing wrapper
//! preserves existing `seaglass-types` paths and adds the pipeline-wrapper
//! bridge needed by document and UI code.

use crate::pipeline::pipeline::Pipeline;
use serde::{Deserialize, Serialize};

pub use seaglass_kernel::editor::{
    CompatibilityPolicy, Edge, EditorNode, GraphError, Port, PortDirection, PortId, PortSpec,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EditorGraph(seaglass_kernel::editor::EditorGraph);

impl EditorGraph {
    /// Create an empty editor graph.
    pub fn new() -> Self {
        Self(seaglass_kernel::editor::EditorGraph::new())
    }

    /// Set a runtime-only custom compatibility callback (serialization will fail).
    /// Reject callbacks that invalidate existing edges without changing the graph.
    pub fn set_compatibility(&mut self, compatibility: seaglass_kernel::editor::CompatibilityFn) -> Result<(), GraphError> {
        self.0.set_compatibility(compatibility)
    }

    /// Set a durable compatibility policy, preserved through serialization.
    pub fn set_compatibility_policy(&mut self, policy: CompatibilityPolicy) -> Result<(), GraphError> {
        self.0.set_compatibility_policy(policy)
    }

    /// The durable compatibility rule used for this graph.
    pub fn compatibility_policy(&self) -> CompatibilityPolicy {
        self.0.compatibility_policy()
    }

    /// Whether compatibility depends on a runtime-only callback.
    pub fn has_runtime_compatibility(&self) -> bool {
        self.0.has_runtime_compatibility()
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

    /// Replace the edge to an occupied input atomically, or connect a vacant input.
    pub fn replace_edge(&mut self, source: PortId, target: PortId) -> Result<(), GraphError> {
        self.0.replace_edge(source, target)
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
    /// Validate node, port, edge, and counter integrity, including mutable node records.
    pub fn validate_integrity(&self) -> Result<(), GraphError> {
        self.0.validate_integrity()
    }


    /// Rebuild port ownership and keep the next ID above all existing IDs.
    pub fn restore_id_counters(&mut self) {
        self.0.restore_id_counters();
    }

    /// Deserialize JSON; raw deserialization validates the same graph invariants.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Build an editor graph from a pipeline wrapper, rejecting invalid role or ID facts.
    pub fn try_from_pipeline(pipeline: &Pipeline) -> Result<Self, GraphError> {
        let kernel_spec = pipeline.durable_spec();
        seaglass_kernel::editor::EditorGraph::try_from_pipeline_spec(&kernel_spec).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_json_rejects_cycle_and_raw_serde_rejects_zero_counter() {
        let mut graph = EditorGraph::new();
        let data = PortSpec::new("data", "dataframe");
        graph.add_node("a", "A", std::slice::from_ref(&data), std::slice::from_ref(&data)).unwrap();
        graph.add_node("b", "B", std::slice::from_ref(&data), std::slice::from_ref(&data)).unwrap();
        let a = graph.node("a").unwrap();
        let a_input = a.input_ports[0].id;
        let a_output = a.output_ports[0].id;
        let b = graph.node("b").unwrap();
        let b_input = b.input_ports[0].id;
        let b_output = b.output_ports[0].id;
        graph.add_edge(a_output, b_input).unwrap();
        let json = serde_json::to_string(&graph).unwrap();
        let roundtrip = EditorGraph::from_json(&json).unwrap();
        assert_eq!(serde_json::to_value(&graph).unwrap(), serde_json::to_value(&roundtrip).unwrap());

        let mut invalid: serde_json::Value = serde_json::from_str(&json).unwrap();
        invalid["next_port_id"] = 0.into();
        assert!(serde_json::from_value::<EditorGraph>(invalid).is_err());

        let mut cycle: serde_json::Value = serde_json::from_str(&json).unwrap();
        cycle["edges"].as_array_mut().unwrap().push(serde_json::json!({
            "source": b_output, "target": a_input
        }));
        assert!(EditorGraph::from_json(&cycle.to_string()).is_err());
    }

    #[test]
    fn durable_seaglass_policy_survives_wrapper_json_roundtrip() {
        let mut graph = EditorGraph::new();
        graph.add_node("source", "Source", &[], &[PortSpec::new("out", "any")]).unwrap();
        graph.add_node("target", "Target", &[PortSpec::new("in", "text")], &[]).unwrap();
        let source = graph.node("source").unwrap().output_ports[0].id;
        let target = graph.node("target").unwrap().input_ports[0].id;
        graph.set_compatibility_policy(CompatibilityPolicy::Seaglass).unwrap();
        graph.add_edge(source, target).unwrap();

        let json = serde_json::to_string(&graph).unwrap();
        let restored = EditorGraph::from_json(&json).unwrap();
        assert_eq!(restored.edges(), graph.edges());
        assert!(restored.validate_integrity().is_ok());
        assert_eq!(serde_json::to_value(&restored).unwrap()["compatibility_policy"], "seaglass");

        let mut forged: serde_json::Value = serde_json::from_str(&json).unwrap();
        forged["compatibility_policy"] = "strict".into();
        assert!(EditorGraph::from_json(&forged.to_string()).is_err());
    }
}
