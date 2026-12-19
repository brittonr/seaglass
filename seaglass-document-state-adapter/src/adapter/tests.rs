use seaglass_command_model::{DocumentUndoSupport, StateAccess};

use crate::policy::Checkpoint;
use crate::{DocumentStateAccessError, DocumentUndoBudget};

use super::*;

const TEST_NODE_ID: &str = "node_test";
const TEST_NODE_NAME: &str = "Test Node";

fn pipeline() -> seaglass_types::pipeline::Pipeline {
    seaglass_types::pipeline::Pipeline::with_nodes(vec![seaglass_types::pipeline::Node::new(
        TEST_NODE_ID.try_into().expect("valid fixture ID"),
        TEST_NODE_NAME,
    )])
}

#[test]
fn pipeline_adapter_materializes_without_fallback() -> Result<(), Box<dyn std::error::Error>> {
    let state = DocumentStateAccess::from_pipeline(pipeline())?;

    assert_eq!(state.read().node_count(), 1);
    assert_eq!(
        state.read().get_node(0).map(|node| node.id.as_str()),
        Some(TEST_NODE_ID)
    );
    Ok(())
}

#[test]
fn malformed_document_cannot_return_empty_success() {
    let result = DocumentStateAccess::from_bytes(b"not-an-automerge-document");

    assert!(matches!(
        result,
        Err(DocumentStateAccessError::Decode { .. })
    ));
}

#[test]
fn invalid_budget_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let result = DocumentStateAccess::with_undo_budget(
        seaglass_document::project::ProjectDocument::new()?,
        DocumentUndoBudget {
            max_entries: 0,
            max_stack_bytes: 1,
        },
    );

    assert!(matches!(
        result,
        Err(DocumentStateAccessError::InvalidBudget { .. })
    ));
    Ok(())
}

#[test]
fn write_and_sync_update_document_state() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = DocumentStateAccess::from_pipeline(pipeline())?;
    state
        .write()
        .add_node(Some("Second".to_string()), Some(TEST_NODE_ID.to_string()))?;
    state.sync()?;
    let materialized = state.document_mut().materialize()?;

    assert_eq!(materialized.pipeline.node_count(), 2);
    assert_eq!(state.read().node_count(), 2);
    Ok(())
}

#[test]
fn checkpoint_undo_and_redo_preserve_state() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = DocumentStateAccess::from_pipeline(pipeline())?;
    state.checkpoint("before add")?;
    state
        .write()
        .add_node(Some("Second".to_string()), Some(TEST_NODE_ID.to_string()))?;
    state.sync()?;

    assert!(state.undo()?);
    assert_eq!(state.read().node_count(), 1);
    assert!(state.redo()?);
    assert_eq!(state.read().node_count(), 2);
    Ok(())
}

#[test]
fn oversized_checkpoint_returns_budget_error() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = DocumentStateAccess::with_undo_budget(
        seaglass_document::project::ProjectDocument::try_from_pipeline(&pipeline())?,
        DocumentUndoBudget {
            max_entries: 1,
            max_stack_bytes: 1,
        },
    )?;
    let result = state.checkpoint("too large");

    assert_eq!(
        result,
        Err(seaglass_command_model::DocumentUndoError::BudgetRejected)
    );
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn malformed_undo_checkpoint_does_not_mutate_pipeline() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = DocumentStateAccess::from_pipeline(pipeline())?;
    state.undo_stack.push(
        Checkpoint {
            bytes: b"invalid-checkpoint".to_vec(),
            description: "bad".to_string(),
        },
        state.undo_budget,
    )?;
    let before = state.read().clone();
    let result = state.undo();

    assert!(matches!(
        result,
        Err(seaglass_command_model::DocumentUndoError::Adapter { .. })
    ));
    assert_eq!(state.read(), &before);
    assert!(state.can_undo());
    assert!(!state.can_redo());
    Ok(())
}
