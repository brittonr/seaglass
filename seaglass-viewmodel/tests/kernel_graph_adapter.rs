#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, Utc};
use seaglass_types::pipeline::{
    EditorGraph, InputSource, Node, Pipeline, Position, Transformation,
};
use seaglass_viewmodel::commands::node_commands::{
    AddNodeCommand, CreateConnectionCommand, MoveNodeCommand,
};
use seaglass_viewmodel::commands::{Command, CommandError};
use seaglass_viewmodel::state_access::{DirectStateAccess, StateAccess};

#[cfg(not(target_arch = "wasm32"))]
use std::sync::LazyLock;
#[cfg(target_arch = "wasm32")]
use std::sync::LazyLock;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

const FIXED_TIMESTAMP: &str = "2026-01-01T00:00:00Z";
const THIRD_NODE_ID: &str = "node_3";
const SOURCE_NODE_ID: &str = "node_1";
const THIRD_NODE_NAME: &str = "Third";
const MOVED_X: f64 = 320.0;
const MOVED_Y: f64 = 180.0;
const NODE_ONE_X: f32 = 100.0;
const NODE_ONE_Y: f32 = 100.0;
const NODE_TWO_X: f32 = 240.0;
const NODE_TWO_Y: f32 = 120.0;
static FIXED_MOVE_INSTANT: LazyLock<Instant> = LazyLock::new(Instant::now);

#[test]
fn add_connect_and_move_node_through_kernel() {
    let new_node_id = THIRD_NODE_ID;
    let source_node_id = SOURCE_NODE_ID;
    let first = run_workflow();
    let second = run_workflow();
    let first_graph = EditorGraph::try_from_pipeline(&first).expect("first graph projects");
    let first_graph_json_result = serde_json::to_string(&first_graph);
    assert!(
        first_graph_json_result.is_ok(),
        "serializing first graph should succeed"
    );
    let Ok(first_graph_json) = first_graph_json_result else {
        return;
    };
    let second_graph = EditorGraph::try_from_pipeline(&second).expect("second graph projects");
    let second_graph_json_result = serde_json::to_string(&second_graph);
    assert!(
        second_graph_json_result.is_ok(),
        "serializing second graph should succeed"
    );
    let Ok(second_graph_json) = second_graph_json_result else {
        return;
    };

    assert_eq!(first.pipeline, second.pipeline);
    assert_eq!(first_graph_json, second_graph_json);

    let added_node = first.get_node_by_id(new_node_id);
    assert!(
        added_node.is_some(),
        "workflow should add the requested node"
    );
    let Some(added_node) = added_node else {
        return;
    };
    assert_eq!(added_node.id, new_node_id);
    assert_eq!(
        added_node.input_source,
        InputSource::Node(source_node_id.try_into().expect("valid fixture ID"))
    );
    assert_eq!(
        added_node.position,
        Some(Position::new(MOVED_X as f32, MOVED_Y as f32))
    );
}

#[test]
fn duplicate_node_id_is_rejected_through_kernel_adapter() {
    let mut state = DirectStateAccess::new(seed_pipeline());
    let mut duplicate = AddNodeCommand::new_at(
        make_node(NodeSpec {
            id: SOURCE_NODE_ID,
            name: "Duplicate",
        }),
        fixed_timestamp(),
    );

    let result = duplicate.execute(&mut state);

    assert!(
        matches!(result, Err(CommandError::InvalidState(_))),
        "duplicate node add should fail with InvalidState"
    );
    if let Err(CommandError::InvalidState(message)) = result {
        assert_eq!(message, "node with id node_1 already exists");
    }
    assert_eq!(state.read().pipeline.len(), 2);
}

#[test]
fn invalid_add_node_name_returns_command_error_without_mutating_pipeline() {
    let mut state = DirectStateAccess::new(seed_pipeline());
    let original = state.read().durable_spec();
    let mut node = make_node(NodeSpec {
        id: THIRD_NODE_ID,
        name: THIRD_NODE_NAME,
    });
    node.name.clear();

    let mut command = AddNodeCommand::new_at(node, fixed_timestamp());
    match command.execute(&mut state) {
        Err(CommandError::InvalidState(message)) => {
            assert_eq!(message, "node node_3 name must not be empty");
        }
        other => panic!("invalid node must return a typed command error: {other:?}"),
    }
    assert_eq!(state.read().durable_spec(), original);
}

fn run_workflow() -> Pipeline {
    let mut state = DirectStateAccess::new(seed_pipeline());

    let mut target = make_node(NodeSpec {
        id: THIRD_NODE_ID,
        name: THIRD_NODE_NAME,
    });
    target
        .transformations
        .push(Transformation::new("UpperCase", "value", "Normalize value"));
    let mut add = AddNodeCommand::new_at(target, fixed_timestamp());
    let add_result = add.execute(&mut state);
    assert!(add_result.is_ok());
    if add_result.is_err() {
        return state.into_pipeline();
    }

    let mut connect =
        CreateConnectionCommand::new_at(SOURCE_NODE_ID, THIRD_NODE_ID, fixed_timestamp());
    let connect_result = connect.execute(&mut state);
    assert!(connect_result.is_ok());
    if connect_result.is_err() {
        return state.into_pipeline();
    }

    let mut move_node = MoveNodeCommand::new_at(
        THIRD_NODE_ID,
        (MOVED_X, MOVED_Y),
        *FIXED_MOVE_INSTANT,
        fixed_timestamp(),
    );
    let move_result = move_node.execute(&mut state);
    assert!(move_result.is_ok());
    if move_result.is_err() {
        return state.into_pipeline();
    }

    state.into_pipeline()
}

fn seed_pipeline() -> Pipeline {
    let mut pipeline = Pipeline::create_pipeline(FIXED_TIMESTAMP.to_string());
    let mut first = make_node(NodeSpec {
        id: SOURCE_NODE_ID,
        name: "First",
    });
    first.position = Some(Position::new(NODE_ONE_X, NODE_ONE_Y));
    let mut second = make_node(NodeSpec {
        id: "node_2",
        name: "Second",
    });
    second.input_source = InputSource::File;
    second.position = Some(Position::new(NODE_TWO_X, NODE_TWO_Y));
    pipeline.pipeline = vec![first, second];
    pipeline.force_rebuild_index();
    pipeline
}

struct NodeSpec<'a> {
    id: &'a str,
    name: &'a str,
}

fn make_node(spec: NodeSpec<'_>) -> Node {
    Node::new((spec.id).try_into().expect("valid fixture ID"), spec.name)
}

fn fixed_timestamp() -> DateTime<Utc> {
    let parsed_result = DateTime::parse_from_rfc3339(FIXED_TIMESTAMP);
    assert!(parsed_result.is_ok(), "fixed timestamp must parse");
    match parsed_result {
        Ok(parsed) => parsed.with_timezone(&Utc),
        Err(_) => DateTime::UNIX_EPOCH,
    }
}
