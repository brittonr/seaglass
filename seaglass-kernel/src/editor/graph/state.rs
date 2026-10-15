const FIRST_PORT_ID: u64 = 1;
const EMPTY_PORT_ID: u64 = 0;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked platform-width conversion uses the non-const TryFrom trait API"
    )
)]
fn storage_len_to_count(len: usize) -> u64 {
    match u64::try_from(len) {
        Ok(count) => count,
        Err(_) => u64::MAX,
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeRecord {
    pub node_id: alloc::string::String,
    pub label: alloc::string::String,
    pub x: f32,
    pub y: f32,
    pub input_ports: alloc::vec::Vec<crate::editor::ports::Port>,
    pub output_ports: alloc::vec::Vec<crate::editor::ports::Port>,
}

pub type EditorNode = NodeRecord;

#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Edge {
    pub source: crate::editor::ports::PortId,
    pub target: crate::editor::ports::PortId,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct EditorGraph {
    pub(super) nodes: alloc::collections::BTreeMap<alloc::string::String, NodeRecord>,
    pub(super) edges: alloc::vec::Vec<Edge>,
    pub(super) next_port_id: u64,
    pub(super) port_owner:
        alloc::collections::BTreeMap<crate::editor::ports::PortId, alloc::string::String>,
    #[serde(skip)]
    pub(super) compat_fn: Option<crate::editor::ports::CompatibilityFn>,
}

impl core::fmt::Debug for EditorGraph {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("EditorGraph")
            .field("nodes", &self.nodes.len())
            .field("edges", &self.edges.len())
            .finish_non_exhaustive()
    }
}

impl Clone for EditorGraph {
    fn clone(&self) -> Self {
        Self {
            nodes: self.nodes.clone(),
            edges: self.edges.clone(),
            next_port_id: self.next_port_id,
            port_owner: self.port_owner.clone(),
            compat_fn: None,
        }
    }
}

impl EditorGraph {
    pub fn new() -> Self {
        Self {
            nodes: alloc::collections::BTreeMap::new(),
            edges: alloc::vec::Vec::new(),
            next_port_id: FIRST_PORT_ID,
            port_owner: alloc::collections::BTreeMap::new(),
            compat_fn: None,
        }
    }

    pub fn set_compatibility(&mut self, compatibility: crate::editor::ports::CompatibilityFn) {
        self.compat_fn = Some(compatibility);
    }

    pub fn node_count(&self) -> u64 {
        storage_len_to_count(self.nodes.len())
    }

    pub fn edge_count(&self) -> u64 {
        storage_len_to_count(self.edges.len())
    }

    pub fn restore_id_counters(&mut self) {
        let greatest_connector_key = self
            .nodes
            .values()
            .flat_map(|node| node.input_ports.iter().chain(node.output_ports.iter()))
            .map(|port| port.id.0)
            .max()
            .unwrap_or(EMPTY_PORT_ID);
        self.next_port_id = greatest_connector_key.saturating_add(FIRST_PORT_ID);
        self.port_owner.clear();
        for node in self.nodes.values() {
            for port in node.input_ports.iter().chain(node.output_ports.iter()) {
                self.port_owner.insert(port.id, node.node_id.clone());
            }
        }
    }

    pub(super) fn next_port_id_step() -> u64 {
        FIRST_PORT_ID
    }
}

impl Default for EditorGraph {
    fn default() -> Self {
        Self::new()
    }
}
