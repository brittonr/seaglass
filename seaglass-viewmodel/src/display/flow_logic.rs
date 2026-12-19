//! Compatibility re-exports from `seaglass-display-model`.
//!
//! New production callers that only need flow geometry or keyboard-navigation
//! helpers should prefer `seaglass_display_model::flow_logic` directly. This
//! module remains the legacy `seaglass_viewmodel::display::flow_logic`
//! compatibility path during facade retirement.

pub use seaglass_display_model::flow_logic::*;

#[cfg(test)]
mod tests {
    use seaglass_types::pipeline::Node;

    const SOURCE_NODE_ID: &str = "source";
    const TARGET_NODE_ID: &str = "target";

    fn node(id: &str) -> Node {
        Node::new((id).try_into().expect("valid fixture ID"), id)
    }

    fn two_node_pipeline() -> Vec<Node> {
        vec![node(SOURCE_NODE_ID), node(TARGET_NODE_ID)]
    }

    #[test]
    fn compatibility_path_matches_owner_candidate_cycle() {
        let nodes = two_node_pipeline();
        let owner = seaglass_display_model::flow_logic::cycle_connect_candidate(
            &nodes,
            SOURCE_NODE_ID,
            None,
            false,
        );
        let compatibility = super::cycle_connect_candidate(&nodes, SOURCE_NODE_ID, None, false);

        assert_eq!(owner, Some(TARGET_NODE_ID.to_string()));
        assert_eq!(compatibility, owner);
    }

    #[test]
    fn compatibility_path_returns_none_for_empty_candidate_set() {
        let nodes: Vec<Node> = Vec::new();
        let owner = seaglass_display_model::flow_logic::cycle_connect_candidate(
            &nodes,
            SOURCE_NODE_ID,
            None,
            false,
        );
        let compatibility = super::cycle_connect_candidate(&nodes, SOURCE_NODE_ID, None, false);

        assert_eq!(owner, None);
        assert_eq!(compatibility, owner);
    }
}
