use super::*;

const NODE_ID: &str = "node_1";
const NODE_NAME: &str = "First";
const MAX_NODE_COUNT: usize = 3;
const CURRENT_NODE_COUNT: usize = 1;
const FULL_NODE_COUNT: usize = MAX_NODE_COUNT;

fn valid_add_facts(existing_node_ids: &[String]) -> NodeAddFacts<'_> {
    NodeAddFacts {
        id: NODE_ID,
        name: NODE_NAME,
        position: Some(NodePositionFacts { x: 1.0, y: 2.0 }),
        existing_node_ids,
        current_node_count: CURRENT_NODE_COUNT,
        max_node_count: MAX_NODE_COUNT,
    }
}

#[test]
fn plans_valid_node_addition() {
    let existing_node_ids = vec!["other".to_string()];

    let plan = plan_add_node(valid_add_facts(&existing_node_ids))
        .expect("valid node should produce an add plan");

    assert_eq!(plan.id, NODE_ID);
}

#[test]
fn plans_valid_node_updates() {
    let name_plan = plan_node_name_update(NodeNameUpdateFacts {
        node_id: NODE_ID,
        name: NODE_NAME,
    })
    .expect("valid name update should plan");
    let position_plan = plan_node_position_update(NodePositionUpdateFacts {
        node_id: NODE_ID,
        position: NodePositionFacts { x: 1.0, y: 2.0 },
    })
    .expect("valid position update should plan");
    let input_plan = plan_input_source_update(InputSourceUpdateFacts {
        node_id: NODE_ID,
        source_node_id: Some("source"),
    })
    .expect("valid input source update should plan");

    assert_eq!(name_plan.node_id, NODE_ID);
    assert_eq!(position_plan.node_id, NODE_ID);
    assert_eq!(input_plan.node_id, NODE_ID);
}

#[test]
fn rejects_missing_node_identity() {
    let existing_node_ids = Vec::new();
    let empty_id_error = plan_add_node(NodeAddFacts {
        id: "",
        ..valid_add_facts(&existing_node_ids)
    })
    .expect_err("empty node id should fail");
    let empty_name_error = plan_node_name_update(NodeNameUpdateFacts {
        node_id: NODE_ID,
        name: "",
    })
    .expect_err("empty name should fail");

    assert_eq!(empty_id_error, PipelineCodecError::EmptyNodeId);
    assert_eq!(
        empty_name_error,
        PipelineCodecError::EmptyNodeName {
            node_id: NODE_ID.to_string()
        }
    );
}

#[test]
fn rejects_duplicate_node_id() {
    let existing_node_ids = vec![NODE_ID.to_string()];

    let error = plan_add_node(valid_add_facts(&existing_node_ids))
        .expect_err("duplicate node id should fail");

    assert_eq!(
        error,
        PipelineCodecError::DuplicateNodeId {
            node_id: NODE_ID.to_string()
        }
    );
}

#[test]
fn rejects_node_capacity() {
    let existing_node_ids = Vec::new();
    let error = plan_add_node(NodeAddFacts {
        current_node_count: FULL_NODE_COUNT,
        ..valid_add_facts(&existing_node_ids)
    })
    .expect_err("full pipeline should fail");

    assert_eq!(error, PipelineCodecError::NodeCapacityExceeded);
}

#[test]
fn rejects_invalid_position() {
    let error = plan_node_position_update(NodePositionUpdateFacts {
        node_id: NODE_ID,
        position: NodePositionFacts {
            x: f32::NAN,
            y: 2.0,
        },
    })
    .expect_err("non-finite position should fail");

    assert_eq!(
        error,
        PipelineCodecError::NonFinitePosition {
            node_id: NODE_ID.to_string()
        }
    );
}

#[test]
fn rejects_empty_input_source_node_id() {
    let error = plan_input_source_update(InputSourceUpdateFacts {
        node_id: NODE_ID,
        source_node_id: Some(""),
    })
    .expect_err("empty source node id should fail");

    assert_eq!(
        error,
        PipelineCodecError::EmptyInputSourceNodeId {
            node_id: NODE_ID.to_string()
        }
    );
}
