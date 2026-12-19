#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Undo equivalence tests: heads-based (Automerge fork_at) undo produces
//! the same pipeline state as the original seed.
//!
//! For each command type, we:
//! 1. Save heads before command execution
//! 2. Execute the command, sync to Automerge
//! 3. Fork at pre-command heads, materialize → snapshot
//! 4. Assert snapshot matches the original seed (on document-tracked fields)

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::pipeline::Pipeline;
use seaglass_types::pipeline::position::Position;
use seaglass_types::pipeline::transformation::{OutputMode, Transformation};
use seaglass_types::pipeline::validation_item::Validation;
use seaglass_types::validation::ValidationMode;

use seaglass_viewmodel::commands::bulk_commands::{
    AddTransformationToMultipleNodesCommand, ClearTransformationsFromNodesCommand,
    DeleteMultipleNodesCommand,
};
use seaglass_viewmodel::commands::node_commands::{
    AddNodeCommand, ChangeNodeInputSourceCommand, CreateConnectionCommand, DeleteConnectionCommand,
    DeleteNodeCommand, MoveNodeCommand,
};
use seaglass_viewmodel::commands::pipeline_commands::{ClearPipelineCommand, LoadPipelineCommand};
use seaglass_viewmodel::commands::transformation_commands::{
    AddTransformationCommand, DeleteTransformationCommand, ReorderTransformationsCommand,
    ToggleTransformationCommand, UpdateTransformationCommand,
};
use seaglass_viewmodel::commands::ui_commands::{
    UpdateNodePositionFallbackCommand, UpdateTransformationOutputModeCommand,
};
use seaglass_viewmodel::commands::validation_commands::{
    AddValidationCommand, DeleteValidationCommand, ReorderValidationsCommand,
    ToggleValidationCommand, UpdateValidationCommand,
};
use seaglass_viewmodel::commands::Command;
use seaglass_viewmodel::document_state_access::DocumentStateAccess;
use seaglass_viewmodel::state_access::StateAccess;

use seaglass_test_time::merge_instant;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn fixed_timestamp() -> DateTime<Utc> {
    let timestamp = chrono::DateTime::parse_from_rfc3339("2026-04-10T00:00:00Z");
    assert!(timestamp.is_ok(), "invalid fixed timestamp literal");
    match timestamp {
        Ok(timestamp) => timestamp.with_timezone(&Utc),
        Err(_) => DateTime::UNIX_EPOCH,
    }
}

fn expect_ok<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            std::process::abort();
        }
    }
}

fn document_state(pipeline: Pipeline) -> DocumentStateAccess {
    expect_ok(
        DocumentStateAccess::from_pipeline(pipeline),
        "document state should materialize",
    )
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
        description: "test transform".to_string(),
        enabled: true,
        index: idx,
        params: Some(HashMap::from([("key".to_string(), "val".to_string())])),
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
    }
}

fn make_validation(name: &str, idx: u32) -> Validation {
    Validation::new(name, "column > 0", "validation failed").with_index(idx)
}

fn seed_pipeline() -> Pipeline {
    let mut p = Pipeline::create_pipeline("2026-01-01T00:00:00Z".to_string());
    let mut n1 = make_node(NodeFixture {
        id: "node_1",
        name: "First",
    });
    n1.transformations = vec![make_transform("col_a", 0), make_transform("col_b", 1)];
    n1.validations = vec![make_validation("val_1", 0)];

    let mut n2 = make_node(NodeFixture {
        id: "node_2",
        name: "Second",
    });
    n2.input_source = InputSource::Node(("node_1".to_string()).try_into().expect("valid fixture ID"));

    p.pipeline = vec![n1, n2];
    p.force_rebuild_index();
    p
}

/// Compare two pipelines on Automerge-tracked fields only.
fn assert_pipelines_equal(a: &Pipeline, b: &Pipeline, ctx: &str) {
    assert_eq!(a.pipeline.len(), b.pipeline.len(), "{ctx}: node count");

    for (i, (na, nb)) in a.pipeline.iter().zip(b.pipeline.iter()).enumerate() {
        assert_eq!(na.id, nb.id, "{ctx}: node[{i}].id");
        assert_eq!(na.name, nb.name, "{ctx}: node[{i}].name");
        assert_eq!(
            na.input_source, nb.input_source,
            "{ctx}: node[{i}].input_source"
        );
        assert_eq!(na.position, nb.position, "{ctx}: node[{i}].position");

        assert_eq!(
            na.transformations.len(),
            nb.transformations.len(),
            "{ctx}: node[{i}].transformations.len"
        );
        for (j, (ta, tb)) in na
            .transformations
            .iter()
            .zip(nb.transformations.iter())
            .enumerate()
        {
            assert_eq!(ta.type_name, tb.type_name, "{ctx}: node[{i}].t[{j}].type");
            assert_eq!(ta.column, tb.column, "{ctx}: node[{i}].t[{j}].column");
            assert_eq!(ta.enabled, tb.enabled, "{ctx}: node[{i}].t[{j}].enabled");
            assert_eq!(ta.index, tb.index, "{ctx}: node[{i}].t[{j}].index");
            assert_eq!(ta.params, tb.params, "{ctx}: node[{i}].t[{j}].params");
            assert_eq!(
                ta.output_mode, tb.output_mode,
                "{ctx}: node[{i}].t[{j}].output_mode"
            );
        }

        assert_eq!(
            na.validations.len(),
            nb.validations.len(),
            "{ctx}: node[{i}].validations.len"
        );
        for (j, (va, vb)) in na.validations.iter().zip(nb.validations.iter()).enumerate() {
            assert_eq!(va.name, vb.name, "{ctx}: node[{i}].v[{j}].name");
            assert_eq!(va.expression, vb.expression, "{ctx}: node[{i}].v[{j}].expr");
            assert_eq!(va.enabled, vb.enabled, "{ctx}: node[{i}].v[{j}].enabled");
            assert_eq!(va.index, vb.index, "{ctx}: node[{i}].v[{j}].index");
        }
    }

    assert_eq!(a.metadata, b.metadata, "{ctx}: metadata");
}

/// Execute a command, then undo via fork_at. Assert result matches original seed.
fn assert_heads_undo_restores_seed<F>(label: &str, seed: Pipeline, make_cmd: F)
where
    F: Fn() -> Box<dyn Command>,
{
    let mut dsa = document_state(seed.clone());
    let heads_before = dsa.document_mut().get_heads();

    let mut cmd = make_cmd();
    expect_ok(cmd.execute(&mut dsa), "execute command");
    dsa.sync().expect("document sync should succeed");

    // Fork at pre-command heads → should match original seed
    let forked = expect_ok(dsa.document_mut().fork_at(&heads_before), "fork_at failed");
    let restored = expect_ok(forked.materialize_fresh(), "materialize failed").pipeline;

    // Build a fresh DSA from the seed to get the Automerge-roundtripped version
    let mut seed_dsa = document_state(seed);
    seed_dsa.sync().expect("document sync should succeed");
    let seed_roundtripped = seed_dsa.read().clone();

    assert_pipelines_equal(&restored, &seed_roundtripped, label);
}

// ---------------------------------------------------------------------------
// Node commands
// ---------------------------------------------------------------------------

#[test]
fn equiv_add_node() {
    assert_heads_undo_restores_seed("AddNode", seed_pipeline(), || {
        Box::new(AddNodeCommand::new_at(
            make_node(NodeFixture {
                id: "node_3",
                name: "Third",
            }),
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_delete_node() {
    assert_heads_undo_restores_seed("DeleteNode", seed_pipeline(), || {
        Box::new(DeleteNodeCommand::new_at("node_1", fixed_timestamp()))
    });
}

#[test]
fn equiv_move_node() {
    assert_heads_undo_restores_seed("MoveNode", seed_pipeline(), || {
        Box::new(MoveNodeCommand::new_at(
            "node_1",
            (500.0, 600.0),
            merge_instant(),
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_create_connection() {
    let mut p = Pipeline::create_pipeline("2026-01-01T00:00:00Z".to_string());
    let n1 = make_node(NodeFixture {
        id: "node_1",
        name: "First",
    });
    let mut n2 = make_node(NodeFixture {
        id: "node_2",
        name: "Second",
    });
    n2.input_source = InputSource::File;
    n2.transformations.push(make_transform("col_a", 0));
    p.pipeline = vec![n1, n2];
    p.force_rebuild_index();
    debug_assert!(p.pipeline.iter().any(|node| node.id == "node_1"));
    debug_assert!(p.pipeline.iter().any(|node| node.id == "node_2"));

    assert_heads_undo_restores_seed("CreateConnection", p, || {
        Box::new(CreateConnectionCommand::new_at(
            "node_1",
            "node_2",
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_delete_connection() {
    assert_heads_undo_restores_seed("DeleteConnection", seed_pipeline(), || {
        Box::new(DeleteConnectionCommand::new_at("node_2", fixed_timestamp()))
    });
}

#[test]
fn equiv_change_node_input_source() {
    assert_heads_undo_restores_seed("ChangeNodeInputSource", seed_pipeline(), || {
        Box::new(ChangeNodeInputSourceCommand::new_at(
            "node_2",
            InputSource::File,
            merge_instant(),
            fixed_timestamp(),
        ))
    });
}

// ---------------------------------------------------------------------------
// Transformation commands
// ---------------------------------------------------------------------------

#[test]
fn equiv_add_transformation() {
    assert_heads_undo_restores_seed("AddTransformation", seed_pipeline(), || {
        Box::new(AddTransformationCommand::new_at(
            "node_2".to_string(),
            make_transform("new_col", 0),
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_delete_transformation() {
    assert_heads_undo_restores_seed("DeleteTransformation", seed_pipeline(), || {
        Box::new(DeleteTransformationCommand::new_at(
            "node_1".to_string(),
            0,
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_update_transformation() {
    let mut updated = make_transform("col_a", 0);
    updated.type_name = TransformationType::UpperCase;
    updated.params = Some(HashMap::new());

    assert_heads_undo_restores_seed("UpdateTransformation", seed_pipeline(), || {
        let u = updated.clone();
        Box::new(UpdateTransformationCommand::new_at(
            "node_1".to_string(),
            0,
            u,
            merge_instant(),
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_reorder_transformations() {
    assert_heads_undo_restores_seed("ReorderTransformations", seed_pipeline(), || {
        Box::new(ReorderTransformationsCommand::new_at(
            "node_1".to_string(),
            vec![1, 0],
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_toggle_transformation() {
    assert_heads_undo_restores_seed("ToggleTransformation", seed_pipeline(), || {
        Box::new(ToggleTransformationCommand::new_at(
            "node_1".to_string(),
            0,
            fixed_timestamp(),
        ))
    });
}

// ---------------------------------------------------------------------------
// Pipeline commands
// ---------------------------------------------------------------------------

#[test]
fn equiv_clear_pipeline() {
    assert_heads_undo_restores_seed("ClearPipeline", seed_pipeline(), || {
        Box::new(ClearPipelineCommand::new_at(fixed_timestamp()))
    });
}

#[test]
fn equiv_load_pipeline() {
    let replacement = Pipeline::create_pipeline("replaced".to_string());
    assert_heads_undo_restores_seed("LoadPipeline", seed_pipeline(), move || {
        Box::new(LoadPipelineCommand::new_at(
            replacement.clone(),
            fixed_timestamp(),
        ))
    });
}

// ---------------------------------------------------------------------------
// Validation commands
// ---------------------------------------------------------------------------

#[test]
fn equiv_add_validation() {
    let v = make_validation("new_val", 1);
    assert_heads_undo_restores_seed("AddValidation", seed_pipeline(), move || {
        Box::new(AddValidationCommand::new_at(
            "node_1".to_string(),
            v.clone(),
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_delete_validation() {
    assert_heads_undo_restores_seed("DeleteValidation", seed_pipeline(), || {
        Box::new(DeleteValidationCommand::new_at(
            "node_1".to_string(),
            0,
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_toggle_validation() {
    assert_heads_undo_restores_seed("ToggleValidation", seed_pipeline(), || {
        Box::new(ToggleValidationCommand::new_at(
            "node_1".to_string(),
            0,
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_reorder_validations() {
    let mut p = seed_pipeline();
    p.pipeline[0].validations.push(make_validation("val_2", 1));

    assert_heads_undo_restores_seed("ReorderValidations", p, || {
        Box::new(ReorderValidationsCommand::new_at(
            "node_1".to_string(),
            vec![1, 0],
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_update_validation() {
    let updated = Validation::new("updated_val", "x > 10", "updated msg")
        .with_index(0)
        .with_mode(ValidationMode::Warn);

    assert_heads_undo_restores_seed("UpdateValidation", seed_pipeline(), move || {
        Box::new(UpdateValidationCommand::new_at(
            "node_1".to_string(),
            0,
            updated.clone(),
            fixed_timestamp(),
        ))
    });
}

// ---------------------------------------------------------------------------
// Bulk commands
// ---------------------------------------------------------------------------

#[test]
fn equiv_delete_multiple_nodes() {
    let mut p = seed_pipeline();
    p.pipeline.push(make_node(NodeFixture {
        id: "node_3",
        name: "Third",
    }));
    p.force_rebuild_index();

    assert_heads_undo_restores_seed("DeleteMultipleNodes", p, || {
        Box::new(DeleteMultipleNodesCommand::new_at(
            vec!["node_1".to_string(), "node_3".to_string()],
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_add_transformation_to_multiple() {
    let t = make_transform("bulk_col", 0);
    assert_heads_undo_restores_seed("AddTransformToMultiple", seed_pipeline(), move || {
        Box::new(AddTransformationToMultipleNodesCommand::new_at(
            vec!["node_1".to_string(), "node_2".to_string()],
            t.clone(),
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_clear_transformations_from_nodes() {
    assert_heads_undo_restores_seed("ClearTransformations", seed_pipeline(), || {
        Box::new(ClearTransformationsFromNodesCommand::new_at(
            vec!["node_1".to_string()],
            fixed_timestamp(),
        ))
    });
}

// ---------------------------------------------------------------------------
// UI commands
// ---------------------------------------------------------------------------

#[test]
fn equiv_update_output_mode() {
    assert_heads_undo_restores_seed("UpdateOutputMode", seed_pipeline(), || {
        Box::new(UpdateTransformationOutputModeCommand::new_at(
            "node_1".to_string(),
            0,
            OutputMode::NewColumn,
            fixed_timestamp(),
        ))
    });
}

#[test]
fn equiv_update_node_position_fallback() {
    assert_heads_undo_restores_seed("UpdateNodePositionFallback", seed_pipeline(), || {
        Box::new(UpdateNodePositionFallbackCommand::new_at(
            0,
            Position::new(999.0, 888.0),
            fixed_timestamp(),
        ))
    });
}

// ---------------------------------------------------------------------------
// DocumentUndoSupport trait tests
// ---------------------------------------------------------------------------

#[test]
fn doc_undo_support_checkpoint_and_undo() {
    use seaglass_viewmodel::state_access::DocumentUndoSupport;

    let seed = seed_pipeline();
    let mut dsa = document_state(seed.clone());

    // Checkpoint before modification
    dsa.checkpoint("add node_3")
        .expect("document checkpoint should succeed");

    let mut cmd = AddNodeCommand::new_at(
        make_node(NodeFixture {
            id: "node_3",
            name: "Third",
        }),
        fixed_timestamp(),
    );
    expect_ok(cmd.execute(&mut dsa), "execute command");
    dsa.sync().expect("document sync should succeed");
    assert_eq!(dsa.read().pipeline.len(), 3);

    // Undo restores to 2 nodes
    assert!(dsa.undo().expect("document undo should succeed"));
    assert_eq!(dsa.read().pipeline.len(), 2);
}

#[test]
fn doc_undo_support_redo() {
    use seaglass_viewmodel::state_access::DocumentUndoSupport;

    let seed = seed_pipeline();
    let mut dsa = document_state(seed);

    dsa.checkpoint("add node_3")
        .expect("document checkpoint should succeed");
    let mut cmd = AddNodeCommand::new_at(
        make_node(NodeFixture {
            id: "node_3",
            name: "Third",
        }),
        fixed_timestamp(),
    );
    expect_ok(cmd.execute(&mut dsa), "execute command");
    dsa.sync().expect("document sync should succeed");

    assert!(dsa.undo().expect("document undo should succeed"));
    assert_eq!(dsa.read().pipeline.len(), 2);

    assert!(dsa.redo().expect("document redo should succeed"));
    assert_eq!(dsa.read().pipeline.len(), 3);
}

#[test]
fn doc_undo_support_nothing_to_undo() {
    use seaglass_viewmodel::state_access::DocumentUndoSupport;

    let mut dsa = document_state(seed_pipeline());
    assert!(!dsa.can_undo());
    assert!(!dsa.undo().expect("document undo should succeed"));
}

#[test]
fn doc_undo_support_multi_step() {
    use seaglass_viewmodel::state_access::DocumentUndoSupport;

    let mut dsa = document_state(seed_pipeline());

    // Step 1: add node
    dsa.checkpoint("add node_3")
        .expect("document checkpoint should succeed");
    let mut cmd1 = AddNodeCommand::new_at(
        make_node(NodeFixture {
            id: "node_3",
            name: "Third",
        }),
        fixed_timestamp(),
    );
    expect_ok(cmd1.execute(&mut dsa), "execute cmd1");
    dsa.sync().expect("document sync should succeed");
    assert_eq!(dsa.read().pipeline.len(), 3);

    // Step 2: add another node
    dsa.checkpoint("add node_4")
        .expect("document checkpoint should succeed");
    let mut cmd2 = AddNodeCommand::new_at(
        make_node(NodeFixture {
            id: "node_4",
            name: "Fourth",
        }),
        fixed_timestamp(),
    );
    expect_ok(cmd2.execute(&mut dsa), "execute cmd2");
    dsa.sync().expect("document sync should succeed");
    assert_eq!(dsa.read().pipeline.len(), 4);

    // Undo step 2
    assert!(dsa.undo().expect("document undo should succeed"));
    assert_eq!(dsa.read().pipeline.len(), 3);

    // Undo step 1
    assert!(dsa.undo().expect("document undo should succeed"));
    assert_eq!(dsa.read().pipeline.len(), 2);

    // Redo both
    assert!(dsa.redo().expect("document redo should succeed"));
    assert_eq!(dsa.read().pipeline.len(), 3);
    assert!(dsa.redo().expect("document redo should succeed"));
    assert_eq!(dsa.read().pipeline.len(), 4);
}
