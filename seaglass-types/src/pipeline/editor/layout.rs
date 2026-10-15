//! Editor layout compatibility adapter for shared pipeline types.
//!
//! `seaglass-ui-model` owns layout algorithms, spacing configuration, snapping,
//! and placement decisions. This module owns only the `EditorGraph` fact adapter
//! plus legacy compatibility wrappers for existing shared-type callers.

use crate::pipeline::editor_graph::EditorGraph;

pub use seaglass_ui_model::flow::editor_layout::{
    compute_editor_layout, snap_to_grid, EditorLayoutEdgeFact, EditorLayoutError,
    EditorLayoutGraphFacts, EditorLayoutNodeFact, EditorLayoutPlacement, EditorLayoutPosition,
    GridCoordinatePx, GridSizePx, LayoutConfig, LayoutDirection, UNPOSITIONED,
};

/// Extract stable graph facts from an `EditorGraph` for the UI-model layout owner.
pub fn editor_layout_graph_facts(graph: &EditorGraph) -> EditorLayoutGraphFacts {
    let nodes = graph
        .node_ids()
        .into_iter()
        .filter_map(|node_id| {
            graph.node(&node_id).map(|node| {
                EditorLayoutNodeFact::new(node_id, Some(EditorLayoutPosition::new(node.x, node.y)))
            })
        })
        .collect();

    let edges = graph
        .edges()
        .iter()
        .filter_map(|edge| {
            let source_node_id = graph.port_owner(edge.source)?;
            let target_node_id = graph.port_owner(edge.target)?;
            Some(EditorLayoutEdgeFact::new(source_node_id, target_node_id))
        })
        .collect();

    EditorLayoutGraphFacts::new(nodes, edges)
}

/// Apply UI-model placement decisions back to an `EditorGraph`.
pub fn apply_editor_layout_placements(
    graph: &mut EditorGraph,
    placements: &[EditorLayoutPlacement],
) -> Result<u32, EditorLayoutError> {
    let mut count = 0_u32;
    for placement in placements {
        let position = placement.position();
        if !position.x_pixels.is_finite() || !position.y_pixels.is_finite() {
            return Err(EditorLayoutError::NonFinitePosition {
                node_id: placement.node_id().to_string(),
                x_pixels: position.x_pixels,
                y_pixels: position.y_pixels,
            });
        }

        let Some(node) = graph.node_mut(placement.node_id()) else {
            return Err(EditorLayoutError::CompatibilityAdapterMissingNode {
                node_id: placement.node_id().to_string(),
            });
        };
        node.x = position.x_pixels;
        node.y = position.y_pixels;
        count = count.saturating_add(1);
    }
    Ok(count)
}

/// Run the UI-owned editor layout algorithm and apply placements to the graph.
pub fn try_auto_layout(
    graph: &mut EditorGraph,
    config: &LayoutConfig,
) -> Result<u32, EditorLayoutError> {
    let facts = editor_layout_graph_facts(graph);
    let placements = compute_editor_layout(&facts, config)?;
    apply_editor_layout_placements(graph, &placements)
}

/// Run auto-layout on the graph, assigning positions to nodes in place.
///
/// This compatibility wrapper preserves the historical infallible API. New
/// callers that need diagnostics should use [`try_auto_layout`].
pub fn auto_layout(graph: &mut EditorGraph, config: &LayoutConfig) {
    if let Err(error) = try_auto_layout(graph, config) {
        panic!("editor layout compatibility wrapper failed: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::port::PortSpec;

    const INPUT_LABEL: &str = "in";
    const OUTPUT_LABEL: &str = "out";
    const DATAFRAME_KIND: &str = "dataframe";
    const NODE_A_ID: &str = "a";
    const NODE_B_ID: &str = "b";
    const NODE_C_ID: &str = "c";
    const NODE_A_LABEL: &str = "A";
    const NODE_B_LABEL: &str = "B";
    const NODE_C_LABEL: &str = "C";
    const PINNED_X: f32 = 500.0;
    const PINNED_Y: f32 = 700.0;
    const INVALID_SPACING_PX: f32 = -1.0;
    const DEFAULT_NODE_WIDTH_PX: f32 = 200.0;
    const DEFAULT_HORIZONTAL_SPACING_PX: f32 = 120.0;
    const EXPECTED_NODE_B_X: f32 = DEFAULT_NODE_WIDTH_PX + DEFAULT_HORIZONTAL_SPACING_PX;
    const MISSING_NODE_ID: &str = "missing";
    const PLACEMENT_X: f32 = 10.0;
    const PLACEMENT_Y: f32 = 20.0;

    fn port_spec(label: &str) -> PortSpec {
        PortSpec::new(label, DATAFRAME_KIND)
    }

    fn sample_graph() -> EditorGraph {
        let mut graph = EditorGraph::new();
        graph
            .add_node(
                NODE_A_ID,
                NODE_A_LABEL,
                &[port_spec(INPUT_LABEL)],
                &[port_spec(OUTPUT_LABEL)],
            )
            .expect("node a should be inserted");
        graph
            .add_node(
                NODE_B_ID,
                NODE_B_LABEL,
                &[port_spec(INPUT_LABEL)],
                &[port_spec(OUTPUT_LABEL)],
            )
            .expect("node b should be inserted");
        graph
            .add_node(
                NODE_C_ID,
                NODE_C_LABEL,
                &[port_spec(INPUT_LABEL)],
                &[port_spec(OUTPUT_LABEL)],
            )
            .expect("node c should be inserted");

        connect_nodes(&mut graph, NODE_A_ID, NODE_B_ID);
        connect_nodes(&mut graph, NODE_B_ID, NODE_C_ID);
        graph
    }

    fn disconnected_graph(node_ids: &[&str]) -> EditorGraph {
        let mut graph = EditorGraph::new();
        for node_id in node_ids {
            graph
                .add_node(
                    *node_id,
                    *node_id,
                    &[port_spec(INPUT_LABEL)],
                    &[port_spec(OUTPUT_LABEL)],
                )
                .expect("disconnected node should be inserted");
        }
        graph
    }

    fn connect_nodes(graph: &mut EditorGraph, source_node_id: &str, target_node_id: &str) {
        let source_port = graph
            .node(source_node_id)
            .expect("source node should exist")
            .output_ports[0]
            .id;
        let target_port = graph
            .node(target_node_id)
            .expect("target node should exist")
            .input_ports[0]
            .id;
        graph
            .add_edge(source_port, target_port)
            .expect("edge should be inserted");
    }

    #[test]
    fn editor_layout_graph_facts_expose_sorted_nodes_and_edges() {
        let graph = sample_graph();

        let facts = editor_layout_graph_facts(&graph);
        let node_ids: Vec<_> = facts
            .nodes()
            .iter()
            .map(EditorLayoutNodeFact::node_id)
            .collect();
        let edge_pairs: Vec<_> = facts
            .edges()
            .iter()
            .map(|edge| (edge.source_node_id(), edge.target_node_id()))
            .collect();

        assert_eq!(node_ids, vec![NODE_A_ID, NODE_B_ID, NODE_C_ID]);
        assert_eq!(
            edge_pairs,
            vec![(NODE_A_ID, NODE_B_ID), (NODE_B_ID, NODE_C_ID)]
        );
    }

    #[test]
    fn auto_layout_orders_linear_graph_left_to_right() {
        let mut graph = sample_graph();
        auto_layout(&mut graph, &LayoutConfig::default());

        let a = graph.node(NODE_A_ID).expect("node a should exist");
        let b = graph.node(NODE_B_ID).expect("node b should exist");
        let c = graph.node(NODE_C_ID).expect("node c should exist");
        assert!(a.x < b.x);
        assert!(b.x < c.x);
        assert_eq!(b.x, EXPECTED_NODE_B_X);
    }

    #[test]
    fn partial_layout_preserves_pinned_nodes() {
        let mut graph = sample_graph();
        graph.node_mut(NODE_A_ID).expect("node a should exist").x = PINNED_X;
        graph.node_mut(NODE_A_ID).expect("node a should exist").y = PINNED_Y;
        graph.node_mut(NODE_B_ID).expect("node b should exist").x = UNPOSITIONED.0;
        graph.node_mut(NODE_B_ID).expect("node b should exist").y = UNPOSITIONED.1;
        graph.node_mut(NODE_C_ID).expect("node c should exist").x = UNPOSITIONED.0;
        graph.node_mut(NODE_C_ID).expect("node c should exist").y = UNPOSITIONED.1;

        auto_layout(
            &mut graph,
            &LayoutConfig {
                partial: true,
                ..LayoutConfig::default()
            },
        );

        let a = graph.node(NODE_A_ID).expect("node a should exist");
        let b = graph.node(NODE_B_ID).expect("node b should exist");
        assert_eq!((a.x, a.y), (PINNED_X, PINNED_Y));
        assert_ne!((b.x, b.y), UNPOSITIONED);
    }

    #[test]
    fn editor_graph_node_ids_are_sorted_alphabetically() {
        let graph = disconnected_graph(&[NODE_C_ID, NODE_A_ID, NODE_B_ID]);
        assert_eq!(graph.node_ids(), vec![NODE_A_ID, NODE_B_ID, NODE_C_ID]);
    }

    #[test]
    fn auto_layout_is_stable_for_disconnected_components() {
        let mut first = disconnected_graph(&["gamma", "alpha", "beta"]);
        let mut second = disconnected_graph(&["beta", "gamma", "alpha"]);

        auto_layout(&mut first, &LayoutConfig::default());
        auto_layout(&mut second, &LayoutConfig::default());

        for node_id in ["alpha", "beta", "gamma"] {
            let left = first.node(node_id).expect("left node should exist");
            let right = second.node(node_id).expect("right node should exist");
            assert_eq!((left.x, left.y), (right.x, right.y));
        }
    }

    #[test]
    fn try_auto_layout_allows_empty_graph_as_noop() {
        let mut graph = EditorGraph::new();

        let count = try_auto_layout(&mut graph, &LayoutConfig::default())
            .expect("empty graph should be an explicit no-op");

        assert_eq!(count, 0_u32);
    }

    #[test]
    fn try_auto_layout_rejects_invalid_spacing_with_owner_error() {
        let mut graph = sample_graph();
        let config = LayoutConfig {
            h_spacing: INVALID_SPACING_PX,
            ..LayoutConfig::default()
        };

        let error =
            try_auto_layout(&mut graph, &config).expect_err("invalid spacing should fail closed");

        assert!(matches!(
            error,
            EditorLayoutError::InvalidPositiveSpacing { .. }
        ));
        assert!(error.to_string().contains("spacing config owner"));
    }

    #[test]
    fn editor_graph_rejects_cycle_before_layout_fact_extraction() {
        let mut graph = disconnected_graph(&[NODE_A_ID, NODE_B_ID]);
        connect_nodes(&mut graph, NODE_A_ID, NODE_B_ID);
        let source_port = graph
            .node(NODE_B_ID)
            .expect("source node should exist")
            .output_ports[0]
            .id;
        let target_port = graph
            .node(NODE_A_ID)
            .expect("target node should exist")
            .input_ports[0]
            .id;

        let error = graph
            .add_edge(source_port, target_port)
            .expect_err("cyclic editor graph should fail before layout");

        assert_eq!(error, crate::pipeline::editor_graph::GraphError::WouldCycle);
    }

    #[test]
    fn compatibility_adapter_rejects_unknown_placement_node() {
        let mut graph = EditorGraph::new();
        let placements = vec![EditorLayoutPlacement::new(
            MISSING_NODE_ID,
            EditorLayoutPosition::new(PLACEMENT_X, PLACEMENT_Y),
        )];

        let error = apply_editor_layout_placements(&mut graph, &placements)
            .expect_err("placement for unknown node should fail closed");

        assert_eq!(
            error,
            EditorLayoutError::CompatibilityAdapterMissingNode {
                node_id: MISSING_NODE_ID.to_string(),
            }
        );
        assert!(error.to_string().contains("compatibility adapter owner"));
    }
}
