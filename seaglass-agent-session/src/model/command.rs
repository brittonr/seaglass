/// Wire text admitted as an owner-owned node identifier.
pub struct AgentNodeIdInput<'a> {
    pub path: &'static str,
    pub value: &'a str,
}

/// Owner-owned typed node identifier admitted from agent command wire strings.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AgentNodeId(String);

impl AgentNodeId {
    /// Admit a node ID from a public wire field.
    ///
    /// Surrounding whitespace is normalized at admission; empty and control-character IDs fail.
    pub fn parse(input: AgentNodeIdInput<'_>) -> AgentResult<Self> {
        let normalized = input.value.trim();
        if normalized.is_empty() {
            return Err(AgentError::validation(
                format!("{} must not be empty", input.path),
                Some(input.path),
            ));
        }
        if normalized.chars().any(char::is_control) {
            return Err(AgentError::validation(
                format!("{} must not contain control characters", input.path),
                Some(input.path),
            ));
        }
        Ok(Self(normalized.to_string()))
    }

    /// Return the admitted node ID as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Convert the typed ID into its normalized string representation.
    pub fn into_string(self) -> String {
        self.0
    }
}

impl std::fmt::Display for AgentNodeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Semantic command submitted by an agent.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentCommand {
    SelectNode {
        node_id: String,
    },
    ClearSelection,
    AddNode {
        node: AgentNodeSpec,
    },
    DeleteNode {
        node_id: String,
    },
    MoveNode {
        node_id: String,
        position: AgentPosition,
    },
    ConnectNodes {
        from_node_id: String,
        to_node_id: String,
    },
    UpdateTransformation {
        node_id: String,
        transformation_index: u32,
        transformation: AgentTransformationSpec,
    },
    AddValidation {
        node_id: String,
        validation: AgentValidationSpec,
    },
    RunValidation,
    RunPipeline,
}

impl AgentCommand {
    /// Return the permission required to execute this command.
    pub fn required_permission(&self) -> AgentPermission {
        match self {
            Self::SelectNode { .. } | Self::ClearSelection => AgentPermission::Select,
            Self::RunValidation => AgentPermission::Validate,
            Self::RunPipeline => AgentPermission::RunPipeline,
            Self::AddNode { .. }
            | Self::DeleteNode { .. }
            | Self::MoveNode { .. }
            | Self::ConnectNodes { .. }
            | Self::UpdateTransformation { .. }
            | Self::AddValidation { .. } => AgentPermission::Edit,
        }
    }

    /// Return whether this command changes durable document/session state.
    pub fn is_mutating(&self) -> bool {
        matches!(
            self,
            Self::AddNode { .. }
                | Self::DeleteNode { .. }
                | Self::MoveNode { .. }
                | Self::ConnectNodes { .. }
                | Self::UpdateTransformation { .. }
                | Self::AddValidation { .. }
        )
    }

    /// Validate command fields that do not require session state.
    pub fn validate(&self) -> AgentResult<()> {
        match self {
            Self::SelectNode { node_id } | Self::DeleteNode { node_id } => {
                AgentNodeId::parse(AgentNodeIdInput {
                    path: "node_id",
                    value: node_id,
                })
                .map(|_| ())
            }
            Self::ClearSelection | Self::RunValidation | Self::RunPipeline => Ok(()),
            Self::AddNode { node } => node.validate(),
            Self::MoveNode { node_id, position } => {
                AgentNodeId::parse(AgentNodeIdInput {
                    path: "node_id",
                    value: node_id,
                })?;
                position.validate()
            }
            Self::ConnectNodes {
                from_node_id,
                to_node_id,
            } => {
                let admitted_from_node_id = AgentNodeId::parse(AgentNodeIdInput {
                    path: "from_node_id",
                    value: from_node_id,
                })?;
                let admitted_to_node_id = AgentNodeId::parse(AgentNodeIdInput {
                    path: "to_node_id",
                    value: to_node_id,
                })?;
                if admitted_from_node_id == admitted_to_node_id {
                    return Err(AgentError::validation(
                        "connection cannot target the same node",
                        Some("to_node_id"),
                    ));
                }
                Ok(())
            }
            Self::UpdateTransformation {
                node_id,
                transformation_index,
                transformation,
                ..
            } => {
                AgentNodeId::parse(AgentNodeIdInput {
                    path: "node_id",
                    value: node_id,
                })?;
                validate_index_hint("transformation_index", *transformation_index)?;
                transformation.validate()
            }
            Self::AddValidation {
                node_id,
                validation,
            } => {
                AgentNodeId::parse(AgentNodeIdInput {
                    path: "node_id",
                    value: node_id,
                })?;
                validation.validate()
            }
        }
    }

    /// Validate command fields against known session state.
    pub fn validate_with_context(&self, context: &AgentValidationContext) -> AgentResult<()> {
        self.validate()?;
        match self {
            Self::SelectNode { node_id }
            | Self::DeleteNode { node_id }
            | Self::MoveNode { node_id, .. }
            | Self::AddValidation { node_id, .. } => context.require_existing_node(node_id),
            Self::UpdateTransformation {
                node_id,
                transformation_index,
                ..
            } => {
                context.require_existing_node(node_id)?;
                context.require_transformation_index(node_id, *transformation_index)
            }
            Self::AddNode { node } => context.require_new_node(&node.id),
            Self::ConnectNodes {
                from_node_id,
                to_node_id,
            } => {
                context.require_existing_node(from_node_id)?;
                context.require_existing_node(to_node_id)
            }
            Self::ClearSelection | Self::RunValidation | Self::RunPipeline => Ok(()),
        }
    }
}

/// Node payload for agent-created nodes.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentNodeSpec {
    pub id: String,
    pub name: String,
    pub kind: Option<String>,
    pub position: AgentPosition,
}

impl AgentNodeSpec {
    /// Validate node payload fields.
    pub fn validate(&self) -> AgentResult<()> {
        AgentNodeId::parse(AgentNodeIdInput {
            path: "node.id",
            value: &self.id,
        })?;
        require_non_empty(RequiredText {
            path: "node.name",
            value: &self.name,
        })?;
        self.position.validate()
    }
}

/// 2D node position.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentPosition {
    pub x: f64,
    pub y: f64,
}

impl AgentPosition {
    /// Validate position values.
    pub fn validate(&self) -> AgentResult<()> {
        if !self.x.is_finite() {
            return Err(AgentError::validation(
                "position x must be finite",
                Some("position.x"),
            ));
        }
        if !self.y.is_finite() {
            return Err(AgentError::validation(
                "position y must be finite",
                Some("position.y"),
            ));
        }
        Ok(())
    }
}

/// Transformation payload for agent edit commands.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentTransformationSpec {
    pub type_name: String,
    pub parameters: Vec<AgentParameter>,
    pub enabled: bool,
}

impl AgentTransformationSpec {
    /// Validate transformation payload fields.
    pub fn validate(&self) -> AgentResult<()> {
        require_non_empty(RequiredText {
            path: "transformation.type_name",
            value: &self.type_name,
        })?;
        require_unique_parameter_keys(&self.parameters)
    }
}

include!("command/validation.rs");
