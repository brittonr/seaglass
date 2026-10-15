use alloc::string::ToString;

const MAX_NODES: usize = 1_000;
const MAX_EDGES: usize = 10_000;

impl super::state::EditorGraph {
    pub fn add_node(
        &mut self,
        node_id: impl Into<alloc::string::String>,
        label: impl Into<alloc::string::String>,
        inputs: &[crate::editor::ports::PortSpec],
        outputs: &[crate::editor::ports::PortSpec],
    ) -> Result<alloc::string::String, super::error::GraphError> {
        if self.nodes.len() >= MAX_NODES {
            return Err(super::error::GraphError::CapacityExceeded(
                "maximum nodes reached",
            ));
        }

        let node_id = node_id.into();
        if self.nodes.contains_key(&node_id) {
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

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "compatibility policy can dispatch through a runtime function pointer"
        )
    )]
    fn check_compatibility(
        &self,
        compatibility: crate::editor::ports::CompatibilityCheck<'_>,
    ) -> bool {
        match &self.compat_fn {
            Some(check_ports_compatible) => check_ports_compatible(compatibility),
            None => crate::editor::ports::default_compatibility(compatibility),
        }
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
            self.next_port_id = self
                .next_port_id
                .saturating_add(super::state::EditorGraph::next_port_id_step());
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
