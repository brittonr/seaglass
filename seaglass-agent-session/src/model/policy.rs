// Current agent policy and validation carry the deferred external-agent boundaries.
// r[verify agent-session.animus-external-harness]
// r[verify agent-session.animus-external-harness.scenario.approval]
// r[verify agent-session.animus-external-harness.scenario.cancel]
// r[verify agent-session.animus-external-harness.scenario.complete]
// r[verify agent-session.animus-external-harness.scenario.intersection]
// r[verify agent-session.animus-external-harness.scenario.isolation]
// r[verify agent-session.animus-external-harness.scenario.non-claim]
// r[verify agent-session.animus-external-harness.scenario.source]
// r[verify agent-session.ucan-remote-agent-admission]
// r[verify agent-session.ucan-remote-agent-admission.scenario.deferred]
// r[verify agent-session.ucan-remote-agent-admission.scenario.invalid]
// r[verify agent-session.ucan-remote-agent-admission.scenario.non-claim]
// r[verify agent-session.ucan-remote-agent-admission.scenario.source-blocked]
// r[verify agent-session.ucan-remote-agent-admission.scenario.trigger]
// r[verify agent-session.ucan-remote-agent-admission.scenario.valid]
// r[verify agent-session.ucan-remote-agent-admission.scenario.widening]

/// Stable result alias for agent-session operations.
pub type AgentResult<T> = Result<T, AgentError>;

/// Opaque identifier for a previewed patch.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct AgentPatchId(pub String);

/// Opaque identifier for an agent transaction.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct AgentTransactionId(pub String);

/// Permission granted to an agent session.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum AgentPermission {
    /// Read-only observation and resource access.
    Observe,
    /// Select entities and change ephemeral UI focus.
    Select,
    /// Preview patches without committing them.
    PreviewPatch,
    /// Commit validated edit commands.
    Edit,
    /// Run validation checks.
    Validate,
    /// Run pipeline execution.
    RunPipeline,
    /// Read artifact metadata or bounded artifact contents.
    ReadArtifacts,
}

/// Trust mode controlling how mutating agent actions are accepted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AgentTrustMode {
    /// Agent can observe but cannot mutate state.
    #[default]
    ReadOnly,
    /// Agent may stage changes, but a user must approve commit.
    ApprovalRequired,
    /// Agent may commit after policy and validation checks pass.
    TrustedAutonomous,
}

/// Explicit trust-policy profile surfaced to MCP clients.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AgentTrustProfile {
    /// Observation and bounded read-only resources only.
    #[default]
    ObserveOnly,
    /// Observation plus non-mutating patch previews.
    PreviewOnly,
    /// Bounded semantic edits through command/history after policy checks.
    SafeEdit,
    /// Full session-control profile for trusted hosts.
    FullSessionControl,
}

/// Semantic action kinds reported as currently available to an agent.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum AgentActionKind {
    Observe,
    SelectNode,
    AddNode,
    DeleteNode,
    MoveNode,
    ConnectNodes,
    UpdateTransformation,
    AddValidation,
    PreviewPatch,
    CommitPatch,
    DiscardPatch,
    RunValidation,
    RunPipeline,
    ReadArtifacts,
}

/// Fine-grained available action entry.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentAvailableAction {
    pub kind: AgentActionKind,
    pub reason: Option<String>,
}

/// Current permission and trust configuration.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentPolicy {
    pub permissions: Vec<AgentPermission>,
    pub trust_mode: AgentTrustMode,
}

impl AgentPolicy {
    /// Construct a read-only policy.
    pub fn read_only() -> Self {
        Self {
            permissions: vec![AgentPermission::Observe],
            trust_mode: AgentTrustMode::ReadOnly,
        }
    }

    /// Return whether the policy includes a permission.
    pub fn allows(&self, permission: AgentPermission) -> bool {
        self.permissions.contains(&permission)
    }

    /// Return the explicit trust profile derived from permissions and mode.
    pub fn trust_profile(&self) -> AgentTrustProfile {
        if self.trust_mode == AgentTrustMode::TrustedAutonomous
            && self.allows(AgentPermission::Edit)
            && self.allows(AgentPermission::RunPipeline)
        {
            AgentTrustProfile::FullSessionControl
        } else if self.trust_mode != AgentTrustMode::ReadOnly && self.allows(AgentPermission::Edit)
        {
            AgentTrustProfile::SafeEdit
        } else if self.allows(AgentPermission::PreviewPatch) {
            AgentTrustProfile::PreviewOnly
        } else {
            AgentTrustProfile::ObserveOnly
        }
    }

    /// Return the action list allowed by this policy.
    pub fn available_actions(&self) -> Vec<AgentAvailableAction> {
        let mut actions = vec![AgentAvailableAction {
            kind: AgentActionKind::Observe,
            reason: Some("observation is always available".to_string()),
        }];
        if self.allows(AgentPermission::Select) {
            actions.push(AgentAvailableAction {
                kind: AgentActionKind::SelectNode,
                reason: None,
            });
        }
        if self.allows(AgentPermission::PreviewPatch) {
            actions.push(AgentAvailableAction {
                kind: AgentActionKind::PreviewPatch,
                reason: None,
            });
        }
        if self.allows(AgentPermission::Edit) && self.trust_mode != AgentTrustMode::ReadOnly {
            actions.extend([
                AgentAvailableAction {
                    kind: AgentActionKind::AddNode,
                    reason: None,
                },
                AgentAvailableAction {
                    kind: AgentActionKind::DeleteNode,
                    reason: None,
                },
                AgentAvailableAction {
                    kind: AgentActionKind::MoveNode,
                    reason: None,
                },
                AgentAvailableAction {
                    kind: AgentActionKind::ConnectNodes,
                    reason: None,
                },
                AgentAvailableAction {
                    kind: AgentActionKind::UpdateTransformation,
                    reason: None,
                },
                AgentAvailableAction {
                    kind: AgentActionKind::AddValidation,
                    reason: None,
                },
                AgentAvailableAction {
                    kind: AgentActionKind::CommitPatch,
                    reason: None,
                },
                AgentAvailableAction {
                    kind: AgentActionKind::DiscardPatch,
                    reason: None,
                },
            ]);
        }
        if self.allows(AgentPermission::Validate) {
            actions.push(AgentAvailableAction {
                kind: AgentActionKind::RunValidation,
                reason: None,
            });
        }
        if self.allows(AgentPermission::RunPipeline) {
            actions.push(AgentAvailableAction {
                kind: AgentActionKind::RunPipeline,
                reason: None,
            });
        }
        if self.allows(AgentPermission::ReadArtifacts) {
            actions.push(AgentAvailableAction {
                kind: AgentActionKind::ReadArtifacts,
                reason: None,
            });
        }
        actions
    }

    /// Authorize a semantic command against this policy.
    pub fn authorize_command(&self, command: &AgentCommand) -> AgentResult<()> {
        let permission = command.required_permission();
        if !self.allows(permission) {
            return Err(AgentError::permission_denied(format!(
                "command requires {permission:?} permission"
            )));
        }
        if command.is_mutating() && self.trust_mode == AgentTrustMode::ReadOnly {
            return Err(AgentError::permission_denied(
                "mutating commands are disabled in read-only trust mode",
            ));
        }
        Ok(())
    }
}
