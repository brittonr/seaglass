/// Request for deterministic planning of the currently migrated agent command family.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentCommandPlanRequest {
    /// Command payload submitted by the agent.
    pub command: AgentCommand,
    /// Policy facts captured by the shell before planning.
    pub policy: AgentPolicy,
    /// State facts captured by the shell before planning.
    pub validation_context: AgentValidationContext,
}

/// Deterministic command plan returned by the pure planning core.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentCommandPlan {
    /// Permission required by the planned command.
    pub required_permission: AgentPermission,
    /// Shell-owned command action to execute after the plan is accepted.
    pub intent: AgentCommandIntent,
    /// Event that preserves the current agent-host compatibility contract.
    pub event: AgentEvent,
}

/// Viewmodel command intent with no command-history, timestamp, or state access.
#[derive(Clone, Debug, PartialEq)]
pub enum AgentCommandIntent {
    SelectNode {
        node_id: String,
    },
    ClearSelection,
    MoveNode {
        node_id: String,
        position: AgentPosition,
    },
}

/// Typed admission facts for the migrated node focus/layout command family.
#[derive(Clone, Debug, PartialEq)]
pub enum AgentNodeFocusAdmission {
    SelectNode {
        node_id: AgentNodeId,
    },
    ClearSelection,
    MoveNode {
        node_id: AgentNodeId,
        position: AgentPosition,
    },
}

/// Structured planning failure before any shell mutation occurs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentCommandPlanError {
    Rejected(AgentError),
    UnsupportedCommand { command_name: &'static str },
}

impl AgentCommandPlanError {
    /// Convert a pure planning error to the stable agent error shape.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new planning failures must fail compilation until their stable agent error mapping is defined"
        )
    )]
    pub fn into_agent_error(self) -> AgentError {
        match self {
            Self::Rejected(error) => error,
            Self::UnsupportedCommand { command_name } => AgentError {
                kind: AgentErrorKind::UnsupportedOperation,
                message: format!(
                    "agent command '{command_name}' is not handled by the node focus planner"
                ),
                path: None,
                entity: None,
                retryable: false,
            },
        }
    }
}

impl From<AgentCommandPlanError> for AgentError {
    fn from(error: AgentCommandPlanError) -> Self {
        error.into_agent_error()
    }
}

/// Plan the migrated node focus/layout command family without shell effects.
pub fn plan_agent_node_focus_command(
    request: AgentCommandPlanRequest,
) -> Result<AgentCommandPlan, AgentCommandPlanError> {
    if !is_node_focus_command(&request.command) {
        return Err(AgentCommandPlanError::UnsupportedCommand {
            command_name: command_name(&request.command),
        });
    }

    request
        .policy
        .authorize_command(&request.command)
        .map_err(AgentCommandPlanError::Rejected)?;
    let admission = admit_agent_node_focus_command(&request.command, &request.validation_context)
        .map_err(AgentCommandPlanError::Rejected)?;

    Ok(plan_admitted_node_focus(
        admission,
        request.command.required_permission(),
    ))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new admitted focus intents must fail compilation until an event and command plan are defined"
    )
)]
fn plan_admitted_node_focus(
    admission: AgentNodeFocusAdmission,
    required_permission: AgentPermission,
) -> AgentCommandPlan {
    match admission {
        AgentNodeFocusAdmission::SelectNode { node_id } => {
            planned_node_selection(node_id.into_string(), required_permission)
        }
        AgentNodeFocusAdmission::ClearSelection => AgentCommandPlan {
            required_permission,
            intent: AgentCommandIntent::ClearSelection,
            event: AgentEvent {
                kind: AgentEventKind::SelectionChanged,
                message: "cleared node selection".to_string(),
                affected_entities: Vec::new(),
                sequence: None,
                revision: None,
            },
        },
        AgentNodeFocusAdmission::MoveNode { node_id, position } => {
            planned_node_move(node_id.into_string(), position, required_permission)
        }
    }
}

fn planned_node_selection(
    node_id: String,
    required_permission: AgentPermission,
) -> AgentCommandPlan {
    AgentCommandPlan {
        required_permission,
        event: command_event(CommandEventFacts {
            message: format!("selected node '{node_id}'"),
            entity_type: "node",
            entity_id: node_id.clone(),
            change: "selected",
        }),
        intent: AgentCommandIntent::SelectNode { node_id },
    }
}

fn planned_node_move(
    node_id: String,
    position: AgentPosition,
    required_permission: AgentPermission,
) -> AgentCommandPlan {
    AgentCommandPlan {
        required_permission,
        event: command_event(CommandEventFacts {
            message: format!("moved node '{node_id}'"),
            entity_type: "node",
            entity_id: node_id.clone(),
            change: "moved",
        }),
        intent: AgentCommandIntent::MoveNode { node_id, position },
    }
}

pub fn admit_agent_node_focus_command(
    command: &AgentCommand,
    context: &AgentValidationContext,
) -> AgentResult<AgentNodeFocusAdmission> {
    match command {
        AgentCommand::SelectNode { node_id } => {
            let node_id = AgentNodeId::parse(AgentNodeIdInput {
                path: "node_id",
                value: node_id,
            })?;
            context.require_existing_node(node_id.as_str())?;
            Ok(AgentNodeFocusAdmission::SelectNode { node_id })
        }
        AgentCommand::ClearSelection => Ok(AgentNodeFocusAdmission::ClearSelection),
        AgentCommand::MoveNode { node_id, position } => {
            let node_id = AgentNodeId::parse(AgentNodeIdInput {
                path: "node_id",
                value: node_id,
            })?;
            position.validate()?;
            context.require_existing_node(node_id.as_str())?;
            Ok(AgentNodeFocusAdmission::MoveNode {
                node_id,
                position: *position,
            })
        }
        unsupported => Err(AgentError::validation(
            format!(
                "agent command '{}' is not part of node focus typed admission",
                command_name(unsupported)
            ),
            None,
        )),
    }
}

fn is_node_focus_command(command: &AgentCommand) -> bool {
    matches!(
        command,
        AgentCommand::SelectNode { .. }
            | AgentCommand::ClearSelection
            | AgentCommand::MoveNode { .. }
    )
}

struct CommandEventFacts {
    message: String,
    entity_type: &'static str,
    entity_id: String,
    change: &'static str,
}

fn command_event(facts: CommandEventFacts) -> AgentEvent {
    AgentEvent {
        kind: AgentEventKind::CommandApplied,
        message: facts.message,
        affected_entities: vec![AgentChangedEntity {
            entity_type: facts.entity_type.to_string(),
            entity_id: facts.entity_id,
            change: facts.change.to_string(),
        }],
        sequence: None,
        revision: None,
    }
}

const fn command_name(command: &AgentCommand) -> &'static str {
    match command {
        AgentCommand::SelectNode { .. } => "select_node",
        AgentCommand::ClearSelection => "clear_selection",
        AgentCommand::AddNode { .. } => "add_node",
        AgentCommand::DeleteNode { .. } => "delete_node",
        AgentCommand::MoveNode { .. } => "move_node",
        AgentCommand::ConnectNodes { .. } => "connect_nodes",
        AgentCommand::UpdateTransformation { .. } => "update_transformation",
        AgentCommand::AddValidation { .. } => "add_validation",
        AgentCommand::RunValidation => "run_validation",
        AgentCommand::RunPipeline => "run_pipeline",
    }
}
