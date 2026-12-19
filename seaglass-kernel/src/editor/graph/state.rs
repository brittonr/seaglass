mod integrity;
mod serialization;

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
/// Durable port compatibility for graph edges. Legacy graphs use `Strict`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityPolicy {
    #[default]
    Strict,
    Seaglass,
}

impl CompatibilityPolicy {
    const fn is_default(&self) -> bool {
        matches!(self, Self::Strict)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every durable compatibility policy must explicitly select its edge semantics"
        )
    )]
    pub(super) fn check(self, compatibility: crate::editor::ports::CompatibilityCheck<'_>) -> bool {
        match self {
            Self::Strict => crate::editor::ports::default_compatibility(compatibility),
            Self::Seaglass => crate::editor::ports::seaglass_compatibility(compatibility),
        }
    }
}

pub struct EditorGraph {
    pub(super) nodes: alloc::collections::BTreeMap<alloc::string::String, NodeRecord>,
    pub(super) edges: alloc::vec::Vec<Edge>,
    pub(super) next_port_id: u64,
    pub(super) port_owner:
        alloc::collections::BTreeMap<crate::editor::ports::PortId, alloc::string::String>,
    pub(super) compatibility_policy: CompatibilityPolicy,
    pub(super) compat_fn: Option<alloc::sync::Arc<crate::editor::ports::CompatibilityFn>>,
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
            compatibility_policy: self.compatibility_policy,
            compat_fn: self.compat_fn.clone(),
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
            compatibility_policy: CompatibilityPolicy::Strict,
            compat_fn: None,
        }
    }

    /// Install a runtime callback only if it accepts every existing edge.
    pub fn set_compatibility(
        &mut self,
        compatibility: crate::editor::ports::CompatibilityFn,
    ) -> Result<(), super::error::GraphError> {
        for edge in &self.edges {
            let source = self.port(edge.source).ok_or(super::error::GraphError::PortNotFound(edge.source))?;
            let target = self.port(edge.target).ok_or(super::error::GraphError::PortNotFound(edge.target))?;
            if !compatibility(crate::editor::ports::CompatibilityCheck {
                source_tag: &source.type_tag,
                target_tag: &target.type_tag,
            }) {
                return Err(super::error::GraphError::IncompatibleTypes {
                    source_tag: source.type_tag.clone(),
                    target_tag: target.type_tag.clone(),
                });
            }
        }
        self.compat_fn = Some(alloc::sync::Arc::new(compatibility));
        Ok(())
    }

    /// Select a serializable compatibility rule; clears any runtime-only callback.
    /// Reject rules that would invalidate an existing edge without changing the graph.
    pub fn set_compatibility_policy(
        &mut self,
        policy: CompatibilityPolicy,
    ) -> Result<(), super::error::GraphError> {
        for edge in &self.edges {
            let source = self.port(edge.source).ok_or(super::error::GraphError::PortNotFound(edge.source))?;
            let target = self.port(edge.target).ok_or(super::error::GraphError::PortNotFound(edge.target))?;
            if !policy.check(crate::editor::ports::CompatibilityCheck {
                source_tag: &source.type_tag,
                target_tag: &target.type_tag,
            }) {
                return Err(super::error::GraphError::IncompatibleTypes {
                    source_tag: source.type_tag.clone(),
                    target_tag: target.type_tag.clone(),
                });
            }
        }
        self.compatibility_policy = policy;
        self.compat_fn = None;
        Ok(())
    }

    /// The durable compatibility rule used to replay graph edges.
    pub fn compatibility_policy(&self) -> CompatibilityPolicy {
        self.compatibility_policy
    }

    /// Whether compatibility depends on a callback that cannot be persisted.
    pub fn has_runtime_compatibility(&self) -> bool {
        self.compat_fn.is_some()
    }

    pub fn node_count(&self) -> u64 {
        storage_len_to_count(self.nodes.len())
    }

    pub fn edge_count(&self) -> u64 {
        storage_len_to_count(self.edges.len())
    }


    /// Rebuild ownership without lowering a valid monotonic counter.
    pub fn restore_id_counters(&mut self) {
        let mut greatest = EMPTY_PORT_ID;
        self.port_owner.clear();
        for (key, node) in &self.nodes {
            for port in node.input_ports.iter().chain(node.output_ports.iter()) {
                greatest = greatest.max(port.id.0);
                self.port_owner.insert(port.id, key.clone());
            }
        }
        self.next_port_id = self.next_port_id.max(greatest.saturating_add(FIRST_PORT_ID));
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
