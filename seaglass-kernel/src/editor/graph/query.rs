pub(super) struct CycleCandidate<'a> {
    pub from_node: &'a str,
    pub to_node: &'a str,
}

impl super::state::EditorGraph {
    pub fn nodes(&self) -> impl Iterator<Item = &super::state::EditorNode> {
        self.nodes.values()
    }

    pub fn node(&self, node_id: &str) -> Option<&super::state::EditorNode> {
        self.nodes.get(node_id)
    }

    pub fn node_mut(&mut self, node_id: &str) -> Option<&mut super::state::EditorNode> {
        self.nodes.get_mut(node_id)
    }

    pub fn edges(&self) -> &[super::state::Edge] {
        &self.edges
    }

    pub fn edges_for_node(&self, node_id: &str) -> alloc::vec::Vec<&super::state::Edge> {
        let Some(node) = self.nodes.get(node_id) else {
            return alloc::vec::Vec::new();
        };
        let node_connectors = collect_port_ids(node);
        self.edges
            .iter()
            .filter(|edge| {
                node_connectors.contains(&edge.source) || node_connectors.contains(&edge.target)
            })
            .collect()
    }

    pub fn port(
        &self,
        port_id: crate::editor::ports::PortId,
    ) -> Option<&crate::editor::ports::Port> {
        let node_id = self.port_owner.get(&port_id)?;
        let node = self.nodes.get(node_id)?;
        node.input_ports
            .iter()
            .chain(node.output_ports.iter())
            .find(|port| port.id == port_id)
    }

    pub fn port_owner(&self, port_id: crate::editor::ports::PortId) -> Option<&str> {
        self.port_owner
            .get(&port_id)
            .map(alloc::string::String::as_str)
    }

    pub fn node_ids(&self) -> alloc::vec::Vec<alloc::string::String> {
        self.nodes.keys().cloned().collect()
    }

    pub(super) fn would_cycle(&self, candidate: CycleCandidate<'_>) -> bool {
        let mut visited: alloc::vec::Vec<alloc::string::String> =
            alloc::vec::Vec::with_capacity(self.nodes.len());
        let mut stack: alloc::vec::Vec<alloc::string::String> =
            alloc::vec::Vec::with_capacity(self.nodes.len());
        stack.push(alloc::string::String::from(candidate.from_node));
        while let Some(current) = stack.pop() {
            if current == candidate.to_node {
                return true;
            }
            if visited.contains(&current) {
                continue;
            }
            visited.push(current.clone());
            stack.extend(self.neighbors_for(&current));
        }
        false
    }

    fn neighbors_for(&self, node_id: &str) -> alloc::vec::Vec<alloc::string::String> {
        let Some(node) = self.nodes.get(node_id) else {
            return alloc::vec::Vec::new();
        };
        let output_ids: alloc::vec::Vec<crate::editor::ports::PortId> =
            node.output_ports.iter().map(|port| port.id).collect();
        self.edges
            .iter()
            .filter_map(|edge| {
                if output_ids.contains(&edge.source) {
                    self.port_owner.get(&edge.target).cloned()
                } else {
                    None
                }
            })
            .collect()
    }
}

pub(super) fn collect_port_ids(
    node: &super::state::EditorNode,
) -> alloc::vec::Vec<crate::editor::ports::PortId> {
    node.input_ports
        .iter()
        .chain(node.output_ports.iter())
        .map(|port| port.id)
        .collect()
}

pub(super) fn validate_edge_direction(
    source: &crate::editor::ports::Port,
    target: &crate::editor::ports::Port,
) -> Result<(), super::error::GraphError> {
    if source.direction == crate::editor::ports::PortDirection::Output
        && target.direction == crate::editor::ports::PortDirection::Input
    {
        Ok(())
    } else {
        Err(super::error::GraphError::WrongDirection)
    }
}
