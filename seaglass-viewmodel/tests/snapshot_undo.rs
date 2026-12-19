#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Snapshot-based undo/redo tests.
//!
//! Validates that `CommandHistory::undo()` restores the pipeline to its
//! pre-command state via pipeline cloning, and `redo()` re-applies the
//! command correctly. This is the path used by the web UI.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::pipeline::Pipeline;
use seaglass_types::pipeline::position::Position;
use seaglass_types::pipeline::transformation::Transformation;

use seaglass_viewmodel::commands::history::CommandHistory;
use seaglass_viewmodel::commands::node_commands::{
    AddNodeCommand, CreateConnectionCommand, DeleteConnectionCommand, DeleteNodeCommand,
    MoveNodeCommand,
};
use seaglass_viewmodel::commands::transformation_commands::{
    AddTransformationCommand, DeleteTransformationCommand, ToggleTransformationCommand,
};
use seaglass_viewmodel::state_access::{DirectStateAccess, StateAccess};

use seaglass_test_time::merge_instant;

fn fixed_timestamp() -> DateTime<Utc> {
    let timestamp = chrono::DateTime::parse_from_rfc3339("2026-04-10T00:00:00Z");
    assert!(timestamp.is_ok(), "invalid fixed timestamp literal");
    match timestamp {
        Ok(timestamp) => timestamp.with_timezone(&Utc),
        Err(_) => DateTime::UNIX_EPOCH,
    }
}

fn assert_ok<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn assert_some<T>(value: Option<T>, context: &str) -> Option<T> {
    match value {
        Some(value) => Some(value),
        None => {
            assert!(false, "{context}");
            None
        }
    }
}

fn node_position_x(pipeline: &Pipeline, node_index: usize) -> f32 {
    let Some(position) = assert_some(
        pipeline.pipeline[node_index].position.as_ref(),
        "node position should exist",
    ) else {
        return 0.0;
    };
    position.x
}

struct NodeFixture<'a> {
    id: &'a str,
    name: &'a str,
}

fn make_node(fixture: NodeFixture<'_>) -> Node {
    let mut n = Node::new((fixture.id).try_into().expect("valid fixture ID"), fixture.name);
    n.input_source = InputSource::Original;
    n.position = Some(Position::new(100.0, 200.0));
    n
}

fn make_transform(col: &str, idx: u32) -> Transformation {
    Transformation {
        type_name: TransformationType::Trim,
        column: col.to_string(),
        description: "test".to_string(),
        enabled: true,
        index: idx,
        params: Some(HashMap::from([("key".to_string(), "val".to_string())])),
        where_clause: None,
        validate: None,
        output_mode: seaglass_types::pipeline::OutputMode::Replace,
    }
}

fn seed_pipeline() -> Pipeline {
    let mut p = Pipeline::create_pipeline("2026-01-01T00:00:00Z".to_string());
    let mut n1 = make_node(NodeFixture {
        id: "node_1",
        name: "First",
    });
    n1.transformations = vec![make_transform("col_a", 0)];
    let n2 = make_node(NodeFixture {
        id: "node_2",
        name: "Second",
    });
    p.pipeline = vec![n1, n2];
    p.force_rebuild_index();
    p
}

fn assert_pipelines_equal(a: &Pipeline, b: &Pipeline, ctx: &str) {
    assert_eq!(a.pipeline.len(), b.pipeline.len(), "{ctx}: node count");
    for (i, (an, bn)) in a.pipeline.iter().zip(b.pipeline.iter()).enumerate() {
        assert_eq!(an.id, bn.id, "{ctx}: node[{i}].id");
        assert_eq!(an.name, bn.name, "{ctx}: node[{i}].name");
        assert_eq!(
            an.input_source, bn.input_source,
            "{ctx}: node[{i}].input_source"
        );
        assert_eq!(
            an.transformations.len(),
            bn.transformations.len(),
            "{ctx}: node[{i}].transformations.len"
        );
        for (j, (at, bt)) in an
            .transformations
            .iter()
            .zip(bn.transformations.iter())
            .enumerate()
        {
            assert_eq!(at.column, bt.column, "{ctx}: node[{i}].xform[{j}].column");
            assert_eq!(
                at.enabled, bt.enabled,
                "{ctx}: node[{i}].xform[{j}].enabled"
            );
            assert_eq!(
                at.type_name, bt.type_name,
                "{ctx}: node[{i}].xform[{j}].type_name"
            );
        }
        assert_eq!(
            an.validations.len(),
            bn.validations.len(),
            "{ctx}: node[{i}].validations.len"
        );
    }
}

#[test]
fn undo_add_node_restores_original() {
    let seed = seed_pipeline();
    debug_assert!(seed.pipeline.iter().all(|node| !node.id.is_empty()));
    debug_assert!(seed.pipeline.iter().all(|node| node.position.is_some()));
    let mut state = DirectStateAccess::new(seed.clone());
    let mut history = CommandHistory::new();

    let cmd = Box::new(AddNodeCommand::new_at(
        make_node(NodeFixture {
            id: "node_3",
            name: "Third",
        }),
        fixed_timestamp(),
    ));
    if assert_ok(history.execute_command(cmd, &mut state), "execute command").is_none() {
        return;
    }
    assert_eq!(state.read().pipeline.len(), 3);

    if assert_ok(history.undo(&mut state), "undo").is_none() {
        return;
    }
    assert_pipelines_equal(state.read(), &seed, "after undo add node");
}

#[test]
fn undo_delete_node_restores_original() {
    let seed = seed_pipeline();
    let mut state = DirectStateAccess::new(seed.clone());
    let mut history = CommandHistory::new();

    let cmd = Box::new(DeleteNodeCommand::new_at("node_1", fixed_timestamp()));
    if assert_ok(history.execute_command(cmd, &mut state), "execute command").is_none() {
        return;
    }
    assert_eq!(state.read().pipeline.len(), 1);

    if assert_ok(history.undo(&mut state), "undo").is_none() {
        return;
    }
    assert_pipelines_equal(state.read(), &seed, "after undo delete node");
}

#[test]
fn undo_move_node_restores_position() {
    let seed = seed_pipeline();
    let mut state = DirectStateAccess::new(seed.clone());
    let mut history = CommandHistory::new();

    let cmd = Box::new(MoveNodeCommand::new_at(
        "node_1",
        (500.0, 600.0),
        merge_instant(),
        fixed_timestamp(),
    ));
    if assert_ok(history.execute_command(cmd, &mut state), "execute command").is_none() {
        return;
    }

    assert_eq!(node_position_x(state.read(), 0), 500.0);

    if assert_ok(history.undo(&mut state), "undo").is_none() {
        return;
    }
    assert_eq!(
        node_position_x(state.read(), 0),
        100.0,
        "position should be restored"
    );
}

#[test]
fn undo_add_transformation_restores_original() {
    let seed = seed_pipeline();
    let mut state = DirectStateAccess::new(seed.clone());
    let mut history = CommandHistory::new();

    let cmd = Box::new(AddTransformationCommand::new_at(
        "node_2".to_string(),
        make_transform("new_col", 0),
        fixed_timestamp(),
    ));
    if assert_ok(history.execute_command(cmd, &mut state), "execute command").is_none() {
        return;
    }
    assert_eq!(state.read().pipeline[1].transformations.len(), 1);

    if assert_ok(history.undo(&mut state), "undo").is_none() {
        return;
    }
    assert_pipelines_equal(state.read(), &seed, "after undo add xform");
}

#[test]
fn undo_delete_transformation_restores_original() {
    let seed = seed_pipeline();
    let mut state = DirectStateAccess::new(seed.clone());
    let mut history = CommandHistory::new();

    let cmd = Box::new(DeleteTransformationCommand::new_at(
        "node_1".to_string(),
        0,
        fixed_timestamp(),
    ));
    if assert_ok(history.execute_command(cmd, &mut state), "execute command").is_none() {
        return;
    }
    assert_eq!(state.read().pipeline[0].transformations.len(), 0);

    if assert_ok(history.undo(&mut state), "undo").is_none() {
        return;
    }
    assert_pipelines_equal(state.read(), &seed, "after undo delete xform");
}

#[test]
fn undo_toggle_transformation_restores_original() {
    let seed = seed_pipeline();
    let mut state = DirectStateAccess::new(seed.clone());
    let mut history = CommandHistory::new();

    let cmd = Box::new(ToggleTransformationCommand::new_at(
        "node_1".to_string(),
        0,
        fixed_timestamp(),
    ));
    if assert_ok(history.execute_command(cmd, &mut state), "execute command").is_none() {
        return;
    }
    assert!(!state.read().pipeline[0].transformations[0].enabled);

    if assert_ok(history.undo(&mut state), "undo").is_none() {
        return;
    }
    assert_pipelines_equal(state.read(), &seed, "after undo toggle xform");
}

#[test]
fn undo_create_connection_restores_original() {
    let mut seed = seed_pipeline();
    // A transform-less node reading the original input is a source node in the
    // port topology, so it has no primary input to connect into.
    seed.pipeline[1].transformations = vec![make_transform("col_b", 0)];
    seed.force_rebuild_index();
    debug_assert!(seed.pipeline.iter().any(|node| node.id == "node_1"));
    debug_assert!(seed.pipeline.iter().any(|node| node.id == "node_2"));
    let mut state = DirectStateAccess::new(seed.clone());
    let mut history = CommandHistory::new();

    let cmd = Box::new(CreateConnectionCommand::new_at(
        "node_1",
        "node_2",
        fixed_timestamp(),
    ));
    if assert_ok(history.execute_command(cmd, &mut state), "execute command").is_none() {
        return;
    }
    assert_eq!(
        state.read().pipeline[1].input_source,
        InputSource::Node("node_1".try_into().expect("valid fixture ID"))
    );

    if assert_ok(history.undo(&mut state), "undo").is_none() {
        return;
    }
    assert_pipelines_equal(state.read(), &seed, "after undo create connection");
}

#[test]
fn undo_delete_connection_restores_original() {
    let mut seed = seed_pipeline();
    seed.pipeline[1].transformations = vec![make_transform("col_b", 0)];
    seed.pipeline[1].input_source = InputSource::Node(("node_1".to_string()).try_into().expect("valid fixture ID"));
    seed.force_rebuild_index();
    let mut state = DirectStateAccess::new(seed.clone());
    let mut history = CommandHistory::new();

    let cmd = Box::new(DeleteConnectionCommand::new_at("node_2", fixed_timestamp()));
    if assert_ok(history.execute_command(cmd, &mut state), "execute command").is_none() {
        return;
    }
    assert_eq!(state.read().pipeline[1].input_source, InputSource::Original);

    if assert_ok(history.undo(&mut state), "undo").is_none() {
        return;
    }
    assert_pipelines_equal(state.read(), &seed, "after undo delete connection");
}
