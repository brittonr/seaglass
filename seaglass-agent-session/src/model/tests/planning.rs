const PLANNER_NODE_ID: &str = "node_a";
const PLANNER_MISSING_NODE_ID: &str = "missing";
const PLANNER_MOVE_X: f64 = 42.0;
const PLANNER_MOVE_Y: f64 = 24.0;
const PLANNER_NODE_ID_WITH_WHITESPACE: &str = " node_a ";
const PLANNER_NODE_ID_WITH_CONTROL: &str = "node\u{7}";

fn select_policy() -> AgentPolicy {
    AgentPolicy {
        permissions: vec![AgentPermission::Observe, AgentPermission::Select],
        trust_mode: AgentTrustMode::ApprovalRequired,
    }
}

fn edit_policy() -> AgentPolicy {
    AgentPolicy {
        permissions: vec![AgentPermission::Observe, AgentPermission::Edit],
        trust_mode: AgentTrustMode::ApprovalRequired,
    }
}

fn planner_context() -> AgentValidationContext {
    AgentValidationContext::new([PLANNER_NODE_ID])
}

fn plan_request(command: AgentCommand, policy: AgentPolicy) -> AgentCommandPlanRequest {
    AgentCommandPlanRequest {
        command,
        policy,
        validation_context: planner_context(),
    }
}

#[test]
fn planner_accepts_valid_select_command_with_stable_intent_and_event() {
    let plan = plan_agent_node_focus_command(plan_request(
        AgentCommand::SelectNode {
            node_id: PLANNER_NODE_ID.to_string(),
        },
        select_policy(),
    ))
    .expect("valid select command should plan");

    assert_eq!(plan.required_permission, AgentPermission::Select);
    assert_eq!(
        plan.intent,
        AgentCommandIntent::SelectNode {
            node_id: PLANNER_NODE_ID.to_string()
        }
    );
    assert_eq!(plan.event.kind, AgentEventKind::CommandApplied);
    assert_eq!(plan.event.message, "selected node 'node_a'");
    assert_eq!(plan.event.affected_entities.len(), 1);
    assert_eq!(plan.event.affected_entities[0].entity_id, PLANNER_NODE_ID);
    assert_eq!(plan.event.affected_entities[0].change, "selected");
}

#[test]
fn planner_normalizes_node_id_through_typed_admission() {
    let plan = plan_agent_node_focus_command(plan_request(
        AgentCommand::SelectNode {
            node_id: PLANNER_NODE_ID_WITH_WHITESPACE.to_string(),
        },
        select_policy(),
    ))
    .expect("typed admission should normalize surrounding whitespace");

    assert_eq!(
        plan.intent,
        AgentCommandIntent::SelectNode {
            node_id: PLANNER_NODE_ID.to_string()
        }
    );
    assert_eq!(plan.event.affected_entities[0].entity_id, PLANNER_NODE_ID);
}

#[test]
fn typed_node_focus_admission_returns_owner_node_id_fact() {
    let admission = admit_agent_node_focus_command(
        &AgentCommand::SelectNode {
            node_id: PLANNER_NODE_ID.to_string(),
        },
        &planner_context(),
    )
    .expect("valid select command should admit typed node fact");

    assert_eq!(
        admission,
        AgentNodeFocusAdmission::SelectNode {
            node_id: AgentNodeId::parse(AgentNodeIdInput {
                path: "node_id",
                value: PLANNER_NODE_ID
            })
            .expect("valid node id")
        }
    );
}

#[test]
fn planner_rejects_control_character_node_id_before_intent() {
    let error = plan_agent_node_focus_command(plan_request(
        AgentCommand::SelectNode {
            node_id: PLANNER_NODE_ID_WITH_CONTROL.to_string(),
        },
        select_policy(),
    ))
    .expect_err("control character node id should be rejected");

    let agent_error = error.into_agent_error();
    assert_eq!(agent_error.kind, AgentErrorKind::Validation);
    assert_eq!(agent_error.path.as_deref(), Some("node_id"));
    assert!(agent_error.message.contains("control characters"));
}

#[test]
fn planner_accepts_clear_selection_with_stable_event() {
    let plan =
        plan_agent_node_focus_command(plan_request(AgentCommand::ClearSelection, select_policy()))
            .expect("clear selection should plan");

    assert_eq!(plan.required_permission, AgentPermission::Select);
    assert_eq!(plan.intent, AgentCommandIntent::ClearSelection);
    assert_eq!(plan.event.kind, AgentEventKind::SelectionChanged);
    assert_eq!(plan.event.message, "cleared node selection");
    assert!(plan.event.affected_entities.is_empty());
}

#[test]
fn planner_accepts_valid_move_command_with_position_intent() {
    let position = AgentPosition {
        x: PLANNER_MOVE_X,
        y: PLANNER_MOVE_Y,
    };
    let plan = plan_agent_node_focus_command(plan_request(
        AgentCommand::MoveNode {
            node_id: PLANNER_NODE_ID.to_string(),
            position,
        },
        edit_policy(),
    ))
    .expect("valid move command should plan");

    assert_eq!(plan.required_permission, AgentPermission::Edit);
    assert_eq!(
        plan.intent,
        AgentCommandIntent::MoveNode {
            node_id: PLANNER_NODE_ID.to_string(),
            position,
        }
    );
    assert_eq!(plan.event.kind, AgentEventKind::CommandApplied);
    assert_eq!(plan.event.message, "moved node 'node_a'");
    assert_eq!(plan.event.affected_entities.len(), 1);
    assert_eq!(plan.event.affected_entities[0].change, "moved");
}

#[test]
fn planner_rejects_missing_select_permission() {
    let error = plan_agent_node_focus_command(plan_request(
        AgentCommand::SelectNode {
            node_id: PLANNER_NODE_ID.to_string(),
        },
        AgentPolicy::read_only(),
    ))
    .expect_err("select permission is required");

    let agent_error = error.into_agent_error();
    assert_eq!(agent_error.kind, AgentErrorKind::PermissionDenied);
    assert!(agent_error.message.contains("Select"));
}

#[test]
fn planner_rejects_missing_node_state() {
    let error = plan_agent_node_focus_command(plan_request(
        AgentCommand::SelectNode {
            node_id: PLANNER_MISSING_NODE_ID.to_string(),
        },
        select_policy(),
    ))
    .expect_err("missing node should be rejected");

    let agent_error = error.into_agent_error();
    assert_eq!(agent_error.kind, AgentErrorKind::Validation);
    assert_eq!(agent_error.path.as_deref(), Some("node_id"));
    assert!(agent_error.message.contains("does not exist"));
}

#[test]
fn planner_rejects_malformed_node_fact() {
    let error = plan_agent_node_focus_command(plan_request(
        AgentCommand::SelectNode {
            node_id: String::new(),
        },
        select_policy(),
    ))
    .expect_err("empty node id should be rejected");

    let agent_error = error.into_agent_error();
    assert_eq!(agent_error.kind, AgentErrorKind::Validation);
    assert_eq!(agent_error.path.as_deref(), Some("node_id"));
}

#[test]
fn planner_rejects_malformed_position_fact() {
    let error = plan_agent_node_focus_command(plan_request(
        AgentCommand::MoveNode {
            node_id: PLANNER_NODE_ID.to_string(),
            position: AgentPosition {
                x: f64::INFINITY,
                y: PLANNER_MOVE_Y,
            },
        },
        edit_policy(),
    ))
    .expect_err("infinite move position should be rejected");

    let agent_error = error.into_agent_error();
    assert_eq!(agent_error.kind, AgentErrorKind::Validation);
    assert_eq!(agent_error.path.as_deref(), Some("position.x"));
}

#[test]
fn planner_rejects_unsupported_command_inputs() {
    let error = plan_agent_node_focus_command(plan_request(
        AgentCommand::RunPipeline,
        AgentPolicy::read_only(),
    ))
    .expect_err("unsupported command should be rejected before shell mutation");

    assert_eq!(
        error,
        AgentCommandPlanError::UnsupportedCommand {
            command_name: "run_pipeline"
        }
    );
    let agent_error = error.into_agent_error();
    assert_eq!(agent_error.kind, AgentErrorKind::UnsupportedOperation);
    assert!(agent_error.message.contains("node focus planner"));
}
