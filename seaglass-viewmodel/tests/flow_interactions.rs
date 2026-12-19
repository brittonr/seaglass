#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for flow canvas hit-testing and connection logic.
//!
//! These are the pure functions that determine what happens when a user
//! clicks on the flow canvas.  Every bug found during the ABP browser
//! testing session (2026-03-31) was in this layer and would have been
//! caught here instantly instead of through 40 minutes of browser debugging.

use seaglass_types::flow::geometry::{
    INPUT_PORT_OFFSET_X, INPUT_PORT_OFFSET_Y, NODE_HEIGHT, NODE_WIDTH, OUTPUT_PORT_OFFSET_X,
    OUTPUT_PORT_OFFSET_Y,
};
use seaglass_types::flow::interactions::{
    find_clicked_node, find_clicked_port, handle_port_connection, is_near_point, point_in_node_rect,
};
use seaglass_types::flow::types::{GraphNodeIndex, UiPoint};
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::position::Position;

// ── Helpers ─────────────────────────────────────────────────────

fn make_node(id: &str, pos: Position) -> Node {
    let mut n = Node::new((id).try_into().expect("valid fixture ID"), id);
    n.position = Some(pos);
    n
}

fn node_position(n: &Node) -> Position {
    assert!(
        n.position.is_some(),
        "test nodes should always have positions"
    );
    let Some(position) = n.position else {
        return Position::new(0.0, 0.0);
    };
    position
}

fn output_port_of(n: &Node) -> UiPoint {
    let p = node_position(n);
    UiPoint::new(p.x + OUTPUT_PORT_OFFSET_X, p.y + OUTPUT_PORT_OFFSET_Y)
}

fn input_port_of(n: &Node) -> UiPoint {
    let p = node_position(n);
    UiPoint::new(p.x + INPUT_PORT_OFFSET_X, p.y + INPUT_PORT_OFFSET_Y)
}

// ── is_near_point ───────────────────────────────────────────────

#[test]
fn near_point_exact_match() {
    assert!(is_near_point(
        UiPoint::new(5.0, 5.0),
        UiPoint::new(5.0, 5.0)
    ));
}

#[test]
fn near_point_within_radius() {
    assert!(is_near_point(
        UiPoint::new(5.0, 5.0),
        UiPoint::new(12.0, 5.0)
    ));
}

#[test]
fn near_point_outside_radius() {
    assert!(!is_near_point(
        UiPoint::new(5.0, 5.0),
        UiPoint::new(16.0, 5.0)
    ));
}

// ── point_in_node_rect ──────────────────────────────────────────

#[test]
fn rect_center_is_inside() {
    let tl = UiPoint::new(100.0, 100.0);
    let center = UiPoint::new(100.0 + NODE_WIDTH / 2.0, 100.0 + NODE_HEIGHT / 2.0);
    assert!(point_in_node_rect(center, tl));
}

#[test]
fn rect_outside_is_outside() {
    let tl = UiPoint::new(100.0, 100.0);
    assert!(!point_in_node_rect(UiPoint::new(50.0, 50.0), tl));
}

#[test]
fn rect_right_edge_is_inside() {
    let tl = UiPoint::new(100.0, 100.0);
    // The output port sits at x = node_x + NODE_WIDTH, which is the
    // right edge.  This point must be inside the rect so that node
    // selection works when clicking near the output port.
    let edge = UiPoint::new(100.0 + NODE_WIDTH, 100.0 + NODE_HEIGHT / 2.0);
    assert!(point_in_node_rect(edge, tl));
}

// ── find_clicked_port ───────────────────────────────────────────

#[test]
fn click_on_output_port_detects_output() {
    let nodes = vec![make_node("a", Position::new(100.0, 100.0))];
    let pin = output_port_of(&nodes[0]);

    let result = find_clicked_port(pin, &nodes);
    assert_eq!(
        result,
        Some((GraphNodeIndex::new(0), true)),
        "should detect output port"
    );
}

#[test]
fn click_on_input_port_detects_input() {
    let nodes = vec![make_node("a", Position::new(100.0, 100.0))];
    let pin = input_port_of(&nodes[0]);

    let result = find_clicked_port(pin, &nodes);
    assert_eq!(
        result,
        Some((GraphNodeIndex::new(0), false)),
        "should detect input port"
    );
}

#[test]
fn click_on_node_center_detects_no_port() {
    let nodes = vec![make_node("a", Position::new(100.0, 100.0))];
    let center = UiPoint::new(200.0, 140.0); // middle of the node

    let result = find_clicked_port(center, &nodes);
    assert_eq!(result, None, "node center is not near any port");
}

#[test]
fn click_on_second_node_port() {
    let nodes = vec![
        make_node("a", Position::new(100.0, 100.0)),
        make_node("b", Position::new(100.0, 300.0)),
    ];
    let pin = input_port_of(&nodes[1]);

    let result = find_clicked_port(pin, &nodes);
    assert_eq!(
        result,
        Some((GraphNodeIndex::new(1), false)),
        "should detect node b input port"
    );
}

// ── Bug regression: port vs node priority ───────────────────────
//
// Before the fix, determine_click_action checked find_clicked_node
// BEFORE find_clicked_port.  Since ports sit inside node rects,
// every port click was swallowed as a node selection.

#[test]
fn output_port_position_is_inside_node_rect() {
    // Prove the overlap exists: the output port IS inside the node rect.
    let node = make_node("a", Position::new(100.0, 100.0));
    let pin = output_port_of(&node);
    let node_tl = UiPoint::new(100.0, 100.0);

    assert!(
        point_in_node_rect(pin, node_tl),
        "output port at ({}, {}) must be inside node rect — \
         this is WHY port detection must run before node detection",
        pin.x,
        pin.y
    );
}

#[test]
fn input_port_position_is_inside_node_rect() {
    let node = make_node("a", Position::new(100.0, 100.0));
    let pin = input_port_of(&node);
    let node_tl = UiPoint::new(100.0, 100.0);

    assert!(
        point_in_node_rect(pin, node_tl),
        "input port at ({}, {}) must be inside node rect",
        pin.x,
        pin.y
    );
}

// ── find_clicked_node ───────────────────────────────────────────

#[test]
fn click_inside_node_finds_it() {
    let nodes = vec![make_node("a", Position::new(100.0, 100.0))];
    let center = UiPoint::new(200.0, 140.0);
    assert_eq!(
        find_clicked_node(center, &nodes),
        Some(GraphNodeIndex::new(0))
    );
}

#[test]
fn click_outside_all_nodes_finds_none() {
    let nodes = vec![make_node("a", Position::new(100.0, 100.0))];
    assert_eq!(find_clicked_node(UiPoint::new(50.0, 50.0), &nodes), None);
}

#[test]
fn click_between_two_nodes_finds_none() {
    let nodes = vec![
        make_node("a", Position::new(100.0, 100.0)),
        make_node("b", Position::new(100.0, 300.0)),
    ];
    // y=250 is between node a (100..180) and node b (300..380)
    assert_eq!(find_clicked_node(UiPoint::new(200.0, 250.0), &nodes), None);
}

// ── handle_port_connection ──────────────────────────────────────

#[test]
fn first_click_on_output_starts_connection() {
    let nodes = vec![
        make_node("a", Position::new(100.0, 100.0)),
        make_node("b", Position::new(100.0, 300.0)),
    ];

    let (connecting, connection) = handle_port_connection(
        GraphNodeIndex::new(0),
        true, // is_output
        None, // no existing connection in progress
        &nodes,
    );

    assert!(connecting.is_some(), "should start a pending connection");
    assert!(connection.is_none(), "no completed connection yet");
    let Some((idx, is_out)) = connecting else {
        return;
    };
    assert_eq!(idx.index(), 0);
    assert!(is_out);
}

#[test]
fn second_click_on_input_completes_connection() {
    let nodes = vec![
        make_node("a", Position::new(100.0, 100.0)),
        make_node("b", Position::new(100.0, 300.0)),
    ];

    // Simulate: first clicked output of node 0
    let connecting_from = Some((GraphNodeIndex::new(0), true));

    let (new_connecting, connection) = handle_port_connection(
        GraphNodeIndex::new(1),
        false, // is_input
        connecting_from,
        &nodes,
    );

    assert!(new_connecting.is_none(), "connection should be cleared");
    assert!(
        connection.is_some(),
        "should produce a completed connection"
    );
    let Some((from_id, to_id)) = connection else {
        return;
    };
    assert_eq!(from_id, "a");
    assert_eq!(to_id, "b");
}

#[test]
fn clicking_same_port_type_does_not_connect() {
    let nodes = vec![
        make_node("a", Position::new(100.0, 100.0)),
        make_node("b", Position::new(100.0, 300.0)),
    ];

    // Started from output of node 0, now click output of node 1
    let connecting_from = Some((GraphNodeIndex::new(0), true));

    let (_, connection) = handle_port_connection(
        GraphNodeIndex::new(1),
        true, // also output — same type
        connecting_from,
        &nodes,
    );

    assert!(
        connection.is_none(),
        "output→output should not create a connection"
    );
}

#[test]
fn reverse_direction_input_to_output_connects() {
    let nodes = vec![
        make_node("a", Position::new(100.0, 100.0)),
        make_node("b", Position::new(100.0, 300.0)),
    ];

    // Started from INPUT of node 1, now click OUTPUT of node 0
    let connecting_from = Some((GraphNodeIndex::new(1), false));

    let (_, connection) = handle_port_connection(
        GraphNodeIndex::new(0),
        true, // output — opposite of starting input
        connecting_from,
        &nodes,
    );

    assert!(connection.is_some());
    let Some((from_id, to_id)) = connection else {
        return;
    };
    // source is the output node (0 = "a"), target is the input node (1 = "b")
    assert_eq!(from_id, "a");
    assert_eq!(to_id, "b");
}

// ── Full wiring scenario ────────────────────────────────────────

#[test]
fn full_wiring_scenario_output_to_input() {
    let nodes = vec![
        make_node("src", Position::new(100.0, 100.0)),
        make_node("dst", Position::new(400.0, 100.0)),
    ];

    // Step 1: Click on src output port
    let src_output = output_port_of(&nodes[0]);
    let src_hit = find_clicked_port(src_output, &nodes);
    assert_eq!(src_hit, Some((GraphNodeIndex::new(0), true)));

    let (connecting, _) = handle_port_connection(GraphNodeIndex::new(0), true, None, &nodes);
    assert!(connecting.is_some());

    // Step 2: Click on dst input port
    let dst_input = input_port_of(&nodes[1]);
    let dst_hit = find_clicked_port(dst_input, &nodes);
    assert_eq!(dst_hit, Some((GraphNodeIndex::new(1), false)));

    let (_, connection) = handle_port_connection(GraphNodeIndex::new(1), false, connecting, &nodes);
    assert_eq!(connection, Some(("src".to_string(), "dst".to_string())));
}
