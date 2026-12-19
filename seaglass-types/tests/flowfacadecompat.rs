#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Compatibility coverage for the legacy `seaglass-types::flow` facade.
//!
//! The canonical flow owner is `seaglass-ui-model::flow`; this test proves the
//! legacy facade still delegates to the owner path without owning new behavior.

const NODE_ID: &str = "legacy-node";
const NODE_X: f32 = 32.0;
const NODE_Y: f32 = 48.0;
const OUTSIDE_X: f32 = -100.0;
const OUTSIDE_Y: f32 = -100.0;
const NODE_INDEX: usize = 0;
const OUTPUT_PORT: bool = true;

fn legacy_node() -> seaglass_types::pipeline::node::Node {
    let mut node = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from(NODE_ID).expect("valid fixture ID"), NODE_ID);
    node.position = Some(seaglass_types::pipeline::position::Position::new(
        NODE_X, NODE_Y,
    ));
    node
}

fn owner_node_view() -> seaglass_ui_model::flow::interactions::FlowNodeView<'static> {
    seaglass_ui_model::flow::interactions::FlowNodeView::from_top_left(
        NODE_ID,
        seaglass_ui_model::flow::types::UiPoint::new(NODE_X, NODE_Y),
    )
}

#[test]
fn flow_geometry_facade_matches_owner_constants() {
    assert_eq!(
        seaglass_types::flow::geometry::NODE_WIDTH,
        seaglass_ui_model::flow::geometry::NODE_WIDTH
    );
    assert_eq!(
        seaglass_types::flow::geometry::NODE_HEIGHT,
        seaglass_ui_model::flow::geometry::NODE_HEIGHT
    );
    assert_eq!(
        seaglass_types::flow::geometry::OUTPUT_PORT_OFFSET_X,
        seaglass_ui_model::flow::geometry::OUTPUT_PORT_OFFSET_X
    );
    assert_eq!(
        seaglass_types::flow::geometry::OUTPUT_PORT_OFFSET_Y,
        seaglass_ui_model::flow::geometry::OUTPUT_PORT_OFFSET_Y
    );
}

#[test]
fn owner_and_legacy_paths_detect_output_port() {
    let owner_nodes = vec![owner_node_view()];
    let owner_output = owner_nodes[NODE_INDEX].output_port;
    let owner_result =
        seaglass_ui_model::flow::interactions::find_clicked_port(owner_output, &owner_nodes);

    let legacy_nodes = vec![legacy_node()];
    let legacy_output = seaglass_types::flow::types::position_to_ui_point(
        legacy_nodes[NODE_INDEX].output_port_position(),
    );
    let legacy_result =
        seaglass_types::flow::interactions::find_clicked_port(legacy_output, &legacy_nodes);

    assert_eq!(
        owner_result,
        Some((
            seaglass_ui_model::flow::types::GraphNodeIndex::new(NODE_INDEX),
            OUTPUT_PORT
        ))
    );
    assert_eq!(legacy_result, owner_result);
}

#[test]
fn owner_and_legacy_paths_reject_clicks_without_nodes() {
    let click = seaglass_ui_model::flow::types::UiPoint::new(OUTSIDE_X, OUTSIDE_Y);
    let owner_nodes = Vec::<seaglass_ui_model::flow::interactions::FlowNodeView<'static>>::new();
    let legacy_nodes = Vec::<seaglass_types::pipeline::node::Node>::new();

    assert_eq!(
        seaglass_ui_model::flow::interactions::find_clicked_node(click, &owner_nodes),
        None
    );
    assert_eq!(
        seaglass_types::flow::interactions::find_clicked_node(click, &legacy_nodes),
        None
    );
    assert_eq!(
        seaglass_ui_model::flow::interactions::find_clicked_port(click, &owner_nodes),
        None
    );
    assert_eq!(
        seaglass_types::flow::interactions::find_clicked_port(click, &legacy_nodes),
        None
    );
}
