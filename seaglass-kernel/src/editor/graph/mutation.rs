use alloc::string::ToString;

pub(super) const MAX_NODES: usize = 1_000;
pub(super) const MAX_EDGES: usize = 10_000;

impl super::state::EditorGraph {
    pub fn add_node(
        &mut self,
        node_id: impl Into<alloc::string::String>,
        label: impl Into<alloc::string::String>,
        inputs: &[crate::editor::ports::PortSpec],
        outputs: &[crate::editor::ports::PortSpec],
    ) -> Result<alloc::string::String, super::error::GraphError> {
        let node_id = node_id.into();
        if node_id.trim().is_empty() {
            return Err(super::error::GraphError::InvalidGraph("node ID must not be empty"));
        }
        let is_replacing = self.nodes.contains_key(&node_id);
        if self.nodes.len() >= MAX_NODES && !is_replacing {
            return Err(super::error::GraphError::CapacityExceeded(
                "maximum nodes reached",
            ));
        }
        let port_count = inputs.len().checked_add(outputs.len()).and_then(|count| u64::try_from(count).ok());
        if port_count.and_then(|count| self.next_port_id.checked_add(count)).is_none() {
            return Err(super::error::GraphError::CapacityExceeded("port IDs exhausted"));
        }

        if is_replacing {
            self.remove_node(&node_id)?;
        }
        let input_connectors =
            self.create_ports(inputs, crate::editor::ports::PortDirection::Input);
        let output_connectors =
            self.create_ports(outputs, crate::editor::ports::PortDirection::Output);
        self.register_port_owners(&node_id, &input_connectors, &output_connectors);
        self.nodes.insert(
            node_id.clone(),
            super::state::EditorNode {
                node_id: node_id.clone(),
                label: label.into(),
                x: 0.0,
                y: 0.0,
                input_ports: input_connectors,
                output_ports: output_connectors,
            },
        );
        Ok(node_id)
    }

    pub fn remove_node(&mut self, node_id: &str) -> Result<(), super::error::GraphError> {
        let removed = self
            .nodes
            .remove(node_id)
            .ok_or_else(|| super::error::GraphError::NodeNotFound(node_id.to_string()))?;
        let removed_connectors = super::query::collect_port_ids(&removed);
        self.edges.retain(|edge| {
            !removed_connectors.contains(&edge.source) && !removed_connectors.contains(&edge.target)
        });
        for connector in removed_connectors {
            self.port_owner.remove(&connector);
        }
        Ok(())
    }

    pub fn add_edge(
        &mut self,
        source: crate::editor::ports::PortId,
        target: crate::editor::ports::PortId,
    ) -> Result<(), super::error::GraphError> {
        if let Some(edge) = self.edges.iter().find(|edge| edge.target == target) {
            if edge.source == source {
                return Err(super::error::GraphError::DuplicateEdge { source, target });
            }
            return Err(super::error::GraphError::OccupiedTarget {
                target,
                existing_source: edge.source,
            });
        }
        if self.edges.len() >= MAX_EDGES {
            return Err(super::error::GraphError::CapacityExceeded(
                "maximum edges reached",
            ));
        }

        let source_connector = self
            .port(source)
            .ok_or(super::error::GraphError::PortNotFound(source))?;
        let target_connector = self
            .port(target)
            .ok_or(super::error::GraphError::PortNotFound(target))?;
        super::query::validate_edge_direction(source_connector, target_connector)?;
        let source_node = self
            .port_owner
            .get(&source)
            .ok_or(super::error::GraphError::PortNotFound(source))?;
        let target_node = self
            .port_owner
            .get(&target)
            .ok_or(super::error::GraphError::PortNotFound(target))?;
        if source_node == target_node {
            return Err(super::error::GraphError::SelfLoop);
        }
        let compatibility = crate::editor::ports::CompatibilityCheck {
            source_tag: &source_connector.type_tag,
            target_tag: &target_connector.type_tag,
        };
        if !self.check_compatibility(compatibility) {
            return Err(super::error::GraphError::IncompatibleTypes {
                source_tag: source_connector.type_tag.clone(),
                target_tag: target_connector.type_tag.clone(),
            });
        }
        if self.would_cycle(super::query::CycleCandidate {
            from_node: target_node,
            to_node: source_node,
        }) {
            return Err(super::error::GraphError::WouldCycle);
        }
        self.edges.push(super::state::Edge { source, target });
        Ok(())
    }

    /// Atomically replace the edge connected to `target`, or connect it if vacant.
    pub fn replace_edge(
        &mut self,
        source: crate::editor::ports::PortId,
        target: crate::editor::ports::PortId,
    ) -> Result<(), super::error::GraphError> {
        let Some(position) = self.edges.iter().position(|edge| edge.target == target) else {
            return self.add_edge(source, target);
        };
        if self.edges[position].source == source {
            return Err(super::error::GraphError::DuplicateEdge { source, target });
        }
        let previous = self.edges.remove(position);
        if let Err(error) = self.add_edge(source, target) {
            self.edges.insert(position, previous);
            return Err(error);
        }
        self.edges[position..].rotate_right(1);
        Ok(())
    }

    pub fn remove_edge(
        &mut self,
        source: crate::editor::ports::PortId,
        target: crate::editor::ports::PortId,
    ) -> Result<(), super::error::GraphError> {
        let edge_position = self
            .edges
            .iter()
            .position(|edge| edge.source == source && edge.target == target)
            .ok_or(super::error::GraphError::EdgeNotFound { source, target })?;
        self.edges.remove(edge_position);
        Ok(())
    }

    fn check_compatibility(
        &self,
        compatibility: crate::editor::ports::CompatibilityCheck<'_>,
    ) -> bool {
        if let Some(check_ports_compatible) = &self.compat_fn {
            return check_ports_compatible(compatibility);
        }
        self.compatibility_policy.check(compatibility)
    }

    fn create_ports(
        &mut self,
        specs: &[crate::editor::ports::PortSpec],
        direction: crate::editor::ports::PortDirection,
    ) -> alloc::vec::Vec<crate::editor::ports::Port> {
        let mut connectors = alloc::vec::Vec::with_capacity(specs.len());
        for spec in specs {
            connectors.push(crate::editor::ports::Port {
                id: crate::editor::ports::PortId(self.next_port_id),
                label: spec.label.clone(),
                type_tag: spec.type_tag.clone(),
                direction,
            });
            self.next_port_id += super::state::EditorGraph::next_port_id_step();
        }
        connectors
    }

    fn register_port_owners(
        &mut self,
        node_id: &str,
        input_connectors: &[crate::editor::ports::Port],
        output_connectors: &[crate::editor::ports::Port],
    ) {
        for port in input_connectors.iter().chain(output_connectors.iter()) {
            self.port_owner.insert(port.id, node_id.to_string());
        }
    }
}
