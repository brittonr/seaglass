//! Pure display logic for the agent-session panel.
//!
//! This module keeps agent panel state derivation independent of Dioxus so the
//! browser shell can render agent/MCP session state without creating a parallel
//! state path.

use seaglass_agent_session::model_owner::{
    AgentActionKind, AgentObservation, AgentPatchPreview, AgentTrustMode, RunStatus,
    ValidationStatus,
};

/// UI-facing model for the agent panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentPanelModel {
    pub status_label: String,
    pub trust_mode_label: String,
    pub selected_node_label: String,
    pub observation_summary: String,
    pub proposed_patch_summary: String,
    pub validation_summary: String,
    pub run_summary: String,
    pub artifact_summary: String,
    pub audit_entries: Vec<String>,
    pub controls: AgentPanelControls,
}

/// Enabled/disabled state for agent panel controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AgentPanelControls {
    pub can_preview: bool,
    pub can_apply: bool,
    pub can_reject: bool,
    pub can_rollback: bool,
    pub can_stop: bool,
}

/// Derive panel text and control state from the current agent observation.
pub fn derive_agent_panel_model(
    observation: &AgentObservation,
    proposed_patch: Option<&AgentPatchPreview>,
    agent_running: bool,
) -> AgentPanelModel {
    let status_label = agent_status_label(agent_running, proposed_patch);
    assert!(!status_label.is_empty());
    assert_eq!(
        observation.graph.node_count,
        observation.pipeline.node_count
    );

    let selected_node_label = observation
        .selected_node_id
        .as_ref()
        .map(|node_id| format!("Selected node: {node_id}"))
        .unwrap_or_else(|| "No node selected".to_string());

    let observation_summary = format!(
        "{} nodes, {} edges, {} dirty nodes",
        observation.graph.node_count,
        observation.graph.edge_count,
        observation.pipeline.dirty_node_count
    );

    let proposed_patch_summary = proposed_patch_summary(proposed_patch);

    let validation_summary = validation_summary(observation);
    let run_summary = run_summary(observation);

    let artifact_summary = observation
        .latest_run
        .as_ref()
        .map(|run| format!("{} artifact handles", run.artifact_count))
        .unwrap_or_else(|| "0 artifact handles".to_string());

    let audit_entries = observation
        .audit
        .recent_events
        .iter()
        .map(|event| format!("{:?}: {}", event.kind, event.message))
        .collect();

    AgentPanelModel {
        status_label,
        trust_mode_label: trust_mode_label(observation.policy.trust_mode).to_string(),
        selected_node_label,
        observation_summary,
        proposed_patch_summary,
        validation_summary,
        run_summary,
        artifact_summary,
        audit_entries,
        controls: derive_controls(observation, proposed_patch, agent_running),
    }
}

/// Return whether a panel action is currently available in the observation.
pub fn has_action(observation: &AgentObservation, action: AgentActionKind) -> bool {
    observation
        .available_actions
        .iter()
        .any(|available| available.kind == action)
}

fn agent_status_label(agent_running: bool, proposed_patch: Option<&AgentPatchPreview>) -> String {
    if agent_running {
        "Agent running".to_string()
    } else if proposed_patch.is_some() {
        "Awaiting approval".to_string()
    } else {
        "Agent idle".to_string()
    }
}

fn proposed_patch_summary(proposed_patch: Option<&AgentPatchPreview>) -> String {
    proposed_patch
        .map(|patch| {
            let blocking_count = patch.blocking_errors.len();
            let changed_count = patch.changed_entities.len();
            format!(
                "{} — {changed_count} changes, {blocking_count} blockers",
                patch.summary
            )
        })
        .unwrap_or_else(|| "No proposed patch".to_string())
}

fn validation_summary(observation: &AgentObservation) -> String {
    observation
        .latest_validation
        .as_ref()
        .map(|validation| {
            let status = validation_status_label(validation.status);
            format!(
                "{status}: {} errors, {} warnings{}",
                validation.error_count,
                validation.warning_count,
                optional_summary(&validation.summary)
            )
        })
        .unwrap_or_else(|| "Validation not run".to_string())
}

fn run_summary(observation: &AgentObservation) -> String {
    observation
        .latest_run
        .as_ref()
        .map(|run| {
            let status = run_status_label(run.status);
            format!("{status}{}", optional_summary(&run.summary))
        })
        .unwrap_or_else(|| "Pipeline not run".to_string())
}

fn derive_controls(
    observation: &AgentObservation,
    proposed_patch: Option<&AgentPatchPreview>,
    agent_running: bool,
) -> AgentPanelControls {
    let has_patch = proposed_patch.is_some();
    let can_commit = has_action(observation, AgentActionKind::CommitPatch);
    let can_discard = has_action(observation, AgentActionKind::DiscardPatch);

    AgentPanelControls {
        can_preview: has_action(observation, AgentActionKind::PreviewPatch) && !agent_running,
        can_apply: has_patch && can_commit && !agent_running,
        can_reject: has_patch && can_discard && !agent_running,
        can_rollback: can_discard && !agent_running,
        can_stop: agent_running,
    }
}

fn trust_mode_label(mode: AgentTrustMode) -> &'static str {
    match mode {
        AgentTrustMode::ReadOnly => "Read-only",
        AgentTrustMode::ApprovalRequired => "Approval required",
        AgentTrustMode::TrustedAutonomous => "Trusted autonomous",
    }
}

fn validation_status_label(status: ValidationStatus) -> &'static str {
    match status {
        ValidationStatus::NotRun => "Not run",
        ValidationStatus::Passed => "Passed",
        ValidationStatus::Warning => "Warning",
        ValidationStatus::Failed => "Failed",
    }
}

fn run_status_label(status: RunStatus) -> &'static str {
    match status {
        RunStatus::NotStarted => "Not started",
        RunStatus::Running => "Running",
        RunStatus::Succeeded => "Succeeded",
        RunStatus::Failed => "Failed",
        RunStatus::Cancelled => "Cancelled",
    }
}

fn optional_summary(summary: &Option<String>) -> String {
    summary
        .as_ref()
        .map(|summary| format!(" — {summary}"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_agent_session::model_owner::{
        AgentAvailableAction, AgentChangedEntity, AgentEventKind, AgentEventSummary, AgentPatchId,
        AgentPermission, AgentPolicy, AgentSessionObservation, AuditObservation, GraphObservation,
        PipelineObservation, ProjectObservation, RunObservation, ValidationObservation,
    };

    fn observation_with_policy(policy: AgentPolicy) -> AgentObservation {
        AgentObservation {
            session: AgentSessionObservation::default(),
            project: Some(ProjectObservation {
                id: "project".to_string(),
                name: Some("Example".to_string()),
                revision: None,
            }),
            selected_node_id: Some("node_a".to_string()),
            selected_node: None,
            graph: GraphObservation {
                node_count: 2,
                edge_count: 1,
                nodes: Vec::new(),
            },
            pipeline: PipelineObservation {
                node_count: 2,
                dirty_node_count: 1,
                has_input_data: true,
                summary: Some("ready".to_string()),
            },
            latest_validation: Some(ValidationObservation {
                status: ValidationStatus::Failed,
                error_count: 1,
                warning_count: 2,
                summary: Some("quality issues".to_string()),
            }),
            latest_run: Some(RunObservation {
                status: RunStatus::Succeeded,
                run_id: Some("run-1".to_string()),
                summary: Some("completed".to_string()),
                scope: None,
                progress: None,
                artifact_count: 3,
                artifacts: Vec::new(),
            }),
            available_actions: policy.available_actions(),
            denied_actions: Vec::new(),
            policy,
            audit: AuditObservation {
                recent_events: vec![AgentEventSummary {
                    kind: AgentEventKind::CommandApplied,
                    message: "selected node_a".to_string(),
                }],
                has_more: false,
            },
            event_cursor: None,
        }
    }

    fn preview() -> AgentPatchPreview {
        AgentPatchPreview {
            patch_id: AgentPatchId("patch-1".to_string()),
            summary: "Add cleanup node".to_string(),
            changed_entities: vec![AgentChangedEntity {
                entity_type: "node".to_string(),
                entity_id: "node_b".to_string(),
                change: "added".to_string(),
            }],
            semantic_diffs: Vec::new(),
            validation: None,
            execution_impact: None,
            expected_artifact_changes: Vec::new(),
            base_revision: None,
            conflict: None,
            blocking_errors: Vec::new(),
        }
    }

    #[test]
    fn panel_model_summarizes_observation_and_patch() {
        let policy = AgentPolicy {
            permissions: vec![
                AgentPermission::Observe,
                AgentPermission::PreviewPatch,
                AgentPermission::Edit,
            ],
            trust_mode: AgentTrustMode::ApprovalRequired,
        };
        let observation = observation_with_policy(policy);

        let model = derive_agent_panel_model(&observation, Some(&preview()), false);

        assert_eq!(model.status_label, "Awaiting approval");
        assert_eq!(model.trust_mode_label, "Approval required");
        assert_eq!(model.selected_node_label, "Selected node: node_a");
        assert_eq!(model.observation_summary, "2 nodes, 1 edges, 1 dirty nodes");
        assert_eq!(
            model.proposed_patch_summary,
            "Add cleanup node — 1 changes, 0 blockers"
        );
        assert_eq!(
            model.validation_summary,
            "Failed: 1 errors, 2 warnings — quality issues"
        );
        assert_eq!(model.run_summary, "Succeeded — completed");
        assert_eq!(model.artifact_summary, "3 artifact handles");
        assert_eq!(model.audit_entries, vec!["CommandApplied: selected node_a"]);
        assert!(model.controls.can_preview);
        assert!(model.controls.can_apply);
        assert!(model.controls.can_reject);
    }

    #[test]
    fn panel_controls_disable_apply_when_policy_denies_edit() {
        let policy = AgentPolicy {
            permissions: vec![AgentPermission::Observe, AgentPermission::PreviewPatch],
            trust_mode: AgentTrustMode::ReadOnly,
        };
        let observation = observation_with_policy(policy);

        let model = derive_agent_panel_model(&observation, Some(&preview()), false);

        assert!(model.controls.can_preview);
        assert!(!model.controls.can_apply);
        assert!(!model.controls.can_reject);
        assert_eq!(model.trust_mode_label, "Read-only");
    }

    #[test]
    fn panel_controls_enable_stop_only_while_running() {
        let policy = AgentPolicy {
            permissions: vec![AgentPermission::Observe, AgentPermission::Edit],
            trust_mode: AgentTrustMode::ApprovalRequired,
        };
        let observation = observation_with_policy(policy);

        let model = derive_agent_panel_model(&observation, Some(&preview()), true);

        assert_eq!(model.status_label, "Agent running");
        assert!(!model.controls.can_preview);
        assert!(!model.controls.can_apply);
        assert!(model.controls.can_stop);
    }

    #[test]
    fn read_only_observation_without_patch_renders_empty_states() {
        let observation = AgentObservation {
            session: AgentSessionObservation::default(),
            project: None,
            selected_node_id: None,
            selected_node: None,
            graph: GraphObservation::default(),
            pipeline: PipelineObservation::default(),
            latest_validation: None,
            latest_run: None,
            available_actions: vec![AgentAvailableAction {
                kind: AgentActionKind::Observe,
                reason: None,
            }],
            denied_actions: Vec::new(),
            policy: AgentPolicy::read_only(),
            audit: AuditObservation::default(),
            event_cursor: None,
        };

        let model = derive_agent_panel_model(&observation, None, false);

        assert_eq!(model.status_label, "Agent idle");
        assert_eq!(model.selected_node_label, "No node selected");
        assert_eq!(model.proposed_patch_summary, "No proposed patch");
        assert_eq!(model.validation_summary, "Validation not run");
        assert_eq!(model.run_summary, "Pipeline not run");
        assert!(!model.controls.can_apply);
        assert!(model.audit_entries.is_empty());
    }
}
