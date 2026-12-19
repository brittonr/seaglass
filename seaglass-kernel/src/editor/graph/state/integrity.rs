use super::super::{error::GraphError, mutation, query};
use super::{EMPTY_PORT_ID, EditorGraph};
use crate::editor::ports::{CompatibilityCheck, PortDirection};

type Dependencies<'a> = alloc::collections::BTreeMap<&'a str, (usize, alloc::vec::Vec<&'a str>)>;

impl EditorGraph {
    /// Validate all graph facts, including fields mutable through public node records.
    pub fn validate_integrity(&self) -> Result<(), GraphError> {
        if self.nodes.len() > mutation::MAX_NODES {
            return Err(GraphError::CapacityExceeded("maximum nodes reached"));
        }
        if self.edges.len() > mutation::MAX_EDGES {
            return Err(GraphError::CapacityExceeded("maximum edges reached"));
        }
        if self.next_port_id == EMPTY_PORT_ID {
            return Err(GraphError::InvalidGraph("next port ID must not be zero"));
        }
        self.validate_node_records()?;
        let mut indegree = self.validate_edge_records()?;
        while let Some((&ready, _)) = indegree.iter().find(|(_, (count, _))| *count == 0) {
            let (_, targets) = indegree.remove(ready).ok_or(GraphError::WouldCycle)?;
            for target in targets {
                let count = &mut indegree.get_mut(target).ok_or(GraphError::WouldCycle)?.0;
                *count = count.checked_sub(1).ok_or(GraphError::WouldCycle)?;
            }
        }
        if !indegree.is_empty() {
            return Err(GraphError::WouldCycle);
        }
        Ok(())
    }

    fn validate_node_records(&self) -> Result<(), GraphError> {
        let mut port_count = 0usize;
        let mut highest_port_id = EMPTY_PORT_ID;
        for (key, node) in &self.nodes {
            if key.trim().is_empty() || key != &node.node_id {
                return Err(GraphError::InvalidGraph(
                    "node map key does not match a nonempty node ID",
                ));
            }
            if !node.x.is_finite() || !node.y.is_finite() {
                return Err(GraphError::InvalidGraph("node position must be finite"));
            }
            for (ports, direction) in [
                (&node.input_ports, PortDirection::Input),
                (&node.output_ports, PortDirection::Output),
            ] {
                for port in ports {
                    if port.id.0 == EMPTY_PORT_ID || port.direction != direction {
                        return Err(GraphError::InvalidGraph(
                            "invalid node port ID or direction",
                        ));
                    }
                    if self.port_owner.get(&port.id) != Some(key) {
                        return Err(GraphError::InvalidGraph("port owner does not match node"));
                    }
                    port_count = port_count
                        .checked_add(1)
                        .ok_or(GraphError::CapacityExceeded("port count overflow"))?;
                    highest_port_id = highest_port_id.max(port.id.0);
                }
            }
        }
        if port_count != self.port_owner.len() {
            return Err(GraphError::InvalidGraph(
                "duplicate port ID or orphan port owner",
            ));
        }
        if highest_port_id >= self.next_port_id {
            return Err(GraphError::InvalidGraph(
                "next port ID must exceed every port ID",
            ));
        }
        Ok(())
    }

    fn validate_edge_records(&self) -> Result<Dependencies<'_>, GraphError> {
        let mut occupied_targets = alloc::collections::BTreeMap::new();
        let mut indegree: Dependencies<'_> = self
            .nodes
            .keys()
            .map(|id| (id.as_str(), (0, alloc::vec::Vec::new())))
            .collect();
        for edge in &self.edges {
            let source = self
                .port(edge.source)
                .ok_or(GraphError::PortNotFound(edge.source))?;
            let target = self
                .port(edge.target)
                .ok_or(GraphError::PortNotFound(edge.target))?;
            query::validate_edge_direction(source, target)?;
            let from = self
                .port_owner
                .get(&edge.source)
                .ok_or(GraphError::PortNotFound(edge.source))?;
            let to = self
                .port_owner
                .get(&edge.target)
                .ok_or(GraphError::PortNotFound(edge.target))?;
            if from == to {
                return Err(GraphError::SelfLoop);
            }
            let check = CompatibilityCheck {
                source_tag: &source.type_tag,
                target_tag: &target.type_tag,
            };
            let is_compatible = self.compat_fn.as_ref().map_or_else(
                || self.compatibility_policy.check(check),
                |policy| policy(check),
            );
            if !is_compatible {
                return Err(GraphError::IncompatibleTypes {
                    source_tag: source.type_tag.clone(),
                    target_tag: target.type_tag.clone(),
                });
            }
            if let Some(existing_source) = occupied_targets.insert(edge.target, edge.source) {
                if existing_source == edge.source {
                    return Err(GraphError::DuplicateEdge {
                        source: edge.source,
                        target: edge.target,
                    });
                }
                return Err(GraphError::OccupiedTarget {
                    target: edge.target,
                    existing_source,
                });
            }
            let count = &mut indegree
                .get_mut(to.as_str())
                .ok_or(GraphError::InvalidGraph("edge owner missing"))?
                .0;
            *count = count
                .checked_add(1)
                .ok_or(GraphError::CapacityExceeded("edge count overflow"))?;
            indegree
                .get_mut(from.as_str())
                .ok_or(GraphError::InvalidGraph("edge owner missing"))?
                .1
                .push(to);
        }
        Ok(indegree)
    }
}
