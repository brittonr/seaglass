//! Pipeline validation and dependency checking

use super::input_source::InputSource;
use super::node::Node;

/// Pipeline validation utilities
pub struct PipelineValidator;

impl PipelineValidator {
    /// Validate the pipeline structure
    pub fn validate_structure<'a>(
        nodes: &[Node],
        get_node_by_id: impl Fn(&str) -> Option<&'a Node>,
    ) -> Vec<String> {
        let mut errors = Vec::with_capacity(nodes.len());

        // Check for circular dependencies
        for node in nodes {
            if Self::has_circular_dependency(&node.id, nodes, &get_node_by_id) {
                errors.push(format!(
                    "Circular dependency detected for node: {}",
                    node.id
                ));
            }
        }

        // Check for missing input sources
        for node in nodes {
            match &node.input_source {
                InputSource::Original | InputSource::File => {
                    // These are always valid
                }
                InputSource::Node(input_id) | InputSource::NodeUnmatched(input_id) => {
                    if get_node_by_id(input_id).is_none() {
                        errors.push(format!(
                            "Node {} references missing input source: {}",
                            node.id, input_id
                        ));
                    }
                }
            }
        }

        errors
    }

    /// Check for circular dependencies.
    ///
    /// Delegates to the canonical `dag::has_cycle` implementation.
    /// Returns `true` if `node_id` participates in a cycle in the current graph.
    pub fn has_circular_dependency<'a>(
        node_id: &str,
        nodes: &[Node],
        _get_node_by_id: impl Fn(&str) -> Option<&'a Node>,
    ) -> bool {
        // Check if any node that sources from node_id creates a cycle
        for node in nodes {
            if let InputSource::Node(ref input_id) = node.input_source {
                if input_id == node_id && super::dag::has_cycle(nodes, node_id, &node.id) {
                    return true;
                }
            }
        }
        // Also check if node_id's own input chain forms a cycle
        if let Some(n) = nodes.iter().find(|n| n.id == node_id) {
            if let InputSource::Node(ref input_id) = n.input_source {
                return super::dag::has_cycle(nodes, input_id, node_id);
            }
        }
        false
    }

    /// Get the dependency chain for a node
    pub fn get_dependency_chain<'a>(
        node_id: &str,
        get_node_by_id: impl Fn(&str) -> Option<&'a Node>,
    ) -> Vec<String> {
        // Pre-allocate; chain length bounded by graph depth
        let mut chain = Vec::with_capacity(16);
        let mut current_id = node_id;

        while let Some(node) = get_node_by_id(current_id) {
            match &node.input_source {
                InputSource::Original | InputSource::File => break,
                InputSource::Node(input_id) | InputSource::NodeUnmatched(input_id) => {
                    // Imported pipelines may already contain a cycle. Do not
                    // include the starting node or duplicate an ancestor.
                    if input_id.as_str() == node_id || chain.iter().any(|id| id == input_id.as_str()) {
                        break;
                    }
                    chain.push(input_id.to_string());
                    current_id = input_id;
                }
            }
        }

        chain.reverse();
        chain
    }

    /// Get nodes that depend on a given node ID
    pub fn get_dependent_nodes<'a>(node_id: &str, nodes: &'a [Node]) -> Vec<&'a Node> {
        nodes
            .iter()
            .filter(|node| matches!(&node.input_source, InputSource::Node(id) if id == node_id))

            .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::{NodeId, Pipeline};

    #[test]
    fn public_dependency_chain_stops_at_imported_matched_and_unmatched_cycles() {
        let mut first = Node::new(NodeId::try_from("node_a").expect("valid fixture ID"), "A");
        let mut second = Node::new(NodeId::try_from("node_b").expect("valid fixture ID"), "B");
        let mut third = Node::new(NodeId::try_from("node_c").expect("valid fixture ID"), "C");
        first.input_source = InputSource::Node(NodeId::try_from("node_b").expect("valid fixture ID"));
        second.input_source = InputSource::NodeUnmatched(NodeId::try_from("node_a").expect("valid fixture ID"));
        third.input_source = InputSource::Node(NodeId::try_from("node_a").expect("valid fixture ID"));
        let pipeline = Pipeline::with_nodes(vec![first, second, third]);

        assert_eq!(pipeline.get_dependency_chain("node_a"), vec!["node_b"]);
        assert_eq!(pipeline.get_dependency_chain("node_b"), vec!["node_a"]);
        assert_eq!(
            pipeline.get_dependency_chain("node_c"),
            vec!["node_b", "node_a"]
        );
    }

    #[test]
    fn public_dependency_chain_keeps_order_for_valid_and_missing_ancestors() {
        let first = Node::new(NodeId::try_from("node_a").expect("valid fixture ID"), "A");
        let mut second = Node::new(NodeId::try_from("node_b").expect("valid fixture ID"), "B");
        let mut third = Node::new(NodeId::try_from("node_c").expect("valid fixture ID"), "C");
        second.input_source = InputSource::NodeUnmatched(NodeId::try_from("node_a").expect("valid fixture ID"));
        third.input_source = InputSource::Node(NodeId::try_from("node_b").expect("valid fixture ID"));
        let mut dangling = Node::new(NodeId::try_from("node_d").expect("valid fixture ID"), "D");
        dangling.input_source = InputSource::Node(NodeId::try_from("node_missing").expect("valid fixture ID"));
        let pipeline = Pipeline::with_nodes(vec![first, second, third, dangling]);
        assert_eq!(
            pipeline.get_dependency_chain("node_c"),
            vec!["node_a", "node_b"]
        );
        assert_eq!(
            pipeline.get_dependency_chain("node_d"),
            vec!["node_missing"]
        );
    }
}
