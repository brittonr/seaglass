//! Imperative shell: agent session panel for MCP/agent-controlled UI state.

use crate::models::DataChannel;
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_agent_session::model_owner::{AgentPermission, AgentPolicy, AgentTrustMode};
use seaglass_types::pipeline::Pipeline;
use seaglass_viewmodel::agent_observation::{
    observe_pipeline, AgentObservationOptions, DEFAULT_AGENT_OBSERVATION_NODE_LIMIT,
};
use seaglass_viewmodel::display::agent_panel_logic::{
    derive_agent_panel_model, AgentPanelControls,
};

fn policy_for_trust_mode(trust_mode: AgentTrustMode) -> AgentPolicy {
    let permissions = match trust_mode {
        AgentTrustMode::ReadOnly => vec![
            AgentPermission::Observe,
            AgentPermission::PreviewPatch,
            AgentPermission::ReadArtifacts,
        ],
        AgentTrustMode::ApprovalRequired | AgentTrustMode::TrustedAutonomous => vec![
            AgentPermission::Observe,
            AgentPermission::Select,
            AgentPermission::PreviewPatch,
            AgentPermission::Edit,
            AgentPermission::Validate,
            AgentPermission::RunPipeline,
            AgentPermission::ReadArtifacts,
        ],
    };

    assert_ne!(permissions.len(), 0);
    assert!(permissions.contains(&AgentPermission::Observe));
    AgentPolicy {
        permissions,
        trust_mode,
    }
}

fn push_audit(mut audit_entries: Signal<Vec<String>>, entry: &'static str) {
    let mut entries = audit_entries.write();
    entries.insert(0, entry.to_string());
    entries.truncate(8);
}

/// Agent session panel.
#[component]
pub fn AgentPanel(
    pipeline_radio: Radio<Pipeline, DataChannel>,
    show_panel: Signal<bool>,
) -> Element {
    let trust_mode = use_signal(|| AgentTrustMode::ApprovalRequired);
    let agent_running = use_signal(|| false);
    let panel_audit_entries = use_signal(Vec::<String>::new);

    if !show_panel() {
        return rsx! {};
    }

    let pipeline = pipeline_radio.read();
    let options = AgentObservationOptions {
        policy: policy_for_trust_mode(trust_mode()),
        project: None,
        max_graph_nodes: DEFAULT_AGENT_OBSERVATION_NODE_LIMIT,
    };
    let observation = observe_pipeline(&pipeline, None, &options);
    let model = derive_agent_panel_model(&observation, None, agent_running());
    let controls = model.controls;
    let audit_entries = {
        let mut entries = panel_audit_entries();
        entries.extend(model.audit_entries.iter().cloned());
        entries
    };

    let mut close_panel = show_panel;
    let mut trust_mode_signal = trust_mode;
    let mut running_signal = agent_running;

    rsx! {
        div {
            class: "panel agent-panel",
            "data-testid": "agent-panel",
            AgentPanelHeader {
                status_label: model.status_label.clone(),
                on_close: move |_| close_panel.set(false),
            }
            div { class: "panel-body agent-panel-body",
                AgentPanelSection { title: "Observation".to_string(),
                    div { "{model.observation_summary}" }
                    div { "{model.selected_node_label}" }
                }
                AgentPanelSection { title: "Proposed patch".to_string(),
                    div { "{model.proposed_patch_summary}" }
                }
                AgentPanelSection { title: "Validation / Run".to_string(),
                    div { "{model.validation_summary}" }
                    div { "{model.run_summary}" }
                    div { "{model.artifact_summary}" }
                }
                AgentTrustModeSelector {
                    active_label: model.trust_mode_label.clone(),
                    on_read_only: move |_| {
                        trust_mode_signal.set(AgentTrustMode::ReadOnly);
                        push_audit(panel_audit_entries, "Trust mode set to read-only");
                    },
                    on_approval: move |_| {
                        trust_mode_signal.set(AgentTrustMode::ApprovalRequired);
                        push_audit(panel_audit_entries, "Trust mode set to approval required");
                    },
                    on_trusted: move |_| {
                        trust_mode_signal.set(AgentTrustMode::TrustedAutonomous);
                        push_audit(panel_audit_entries, "Trust mode set to trusted autonomous");
                    },
                }
                AgentPanelControlsView {
                    controls,
                    on_preview: move |_| push_audit(panel_audit_entries, "Preview requested"),
                    on_apply: move |_| push_audit(panel_audit_entries, "Apply requested"),
                    on_reject: move |_| push_audit(panel_audit_entries, "Reject requested"),
                    on_rollback: move |_| push_audit(panel_audit_entries, "Rollback requested"),
                    on_stop: move |_| {
                        running_signal.set(false);
                        push_audit(panel_audit_entries, "Stop requested");
                    },
                }
                AgentAuditLog { entries: audit_entries }
            }
        }
    }
}

#[component]
fn AgentPanelHeader(status_label: String, on_close: EventHandler<MouseEvent>) -> Element {
    rsx! {
        div { class: "panel-header agent-panel-header",
            h2 { "Agent Session" }
            span { class: "agent-status", "{status_label}" }
            button {
                class: "btn btn-secondary",
                "data-testid": "agent-panel-close",
                onclick: move |event| on_close.call(event),
                "✖"
            }
        }
    }
}

#[component]
fn AgentPanelSection(title: String, children: Element) -> Element {
    rsx! {
        section { class: "agent-panel-section",
            h3 { "{title}" }
            {children}
        }
    }
}

#[component]
fn AgentTrustModeSelector(
    active_label: String,
    on_read_only: EventHandler<MouseEvent>,
    on_approval: EventHandler<MouseEvent>,
    on_trusted: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        section { class: "agent-panel-section agent-trust-mode",
            h3 { "Trust mode" }
            div { "Current: {active_label}" }
            div { class: "agent-panel-actions",
                button {
                    class: "btn btn-secondary",
                    "data-testid": "agent-trust-read-only",
                    onclick: move |event| on_read_only.call(event),
                    "Read-only"
                }
                button {
                    class: "btn btn-secondary",
                    "data-testid": "agent-trust-approval",
                    onclick: move |event| on_approval.call(event),
                    "Approval required"
                }
                button {
                    class: "btn btn-secondary",
                    "data-testid": "agent-trust-trusted",
                    onclick: move |event| on_trusted.call(event),
                    "Trusted autonomous"
                }
            }
        }
    }
}

#[component]
fn AgentPanelControlsView(
    controls: AgentPanelControls,
    on_preview: EventHandler<MouseEvent>,
    on_apply: EventHandler<MouseEvent>,
    on_reject: EventHandler<MouseEvent>,
    on_rollback: EventHandler<MouseEvent>,
    on_stop: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        section { class: "agent-panel-section agent-panel-controls",
            h3 { "Controls" }
            div { class: "agent-panel-actions",
                button {
                    class: "btn btn-secondary",
                    "data-testid": "agent-preview-button",
                    disabled: !controls.can_preview,
                    onclick: move |event| on_preview.call(event),
                    "Preview"
                }
                button {
                    class: "btn btn-primary",
                    "data-testid": "agent-apply-button",
                    disabled: !controls.can_apply,
                    onclick: move |event| on_apply.call(event),
                    "Apply"
                }
                button {
                    class: "btn btn-secondary",
                    "data-testid": "agent-reject-button",
                    disabled: !controls.can_reject,
                    onclick: move |event| on_reject.call(event),
                    "Reject"
                }
                button {
                    class: "btn btn-secondary",
                    "data-testid": "agent-rollback-button",
                    disabled: !controls.can_rollback,
                    onclick: move |event| on_rollback.call(event),
                    "Rollback"
                }
                button {
                    class: "btn btn-danger",
                    "data-testid": "agent-stop-button",
                    disabled: !controls.can_stop,
                    onclick: move |event| on_stop.call(event),
                    "Stop"
                }
            }
        }
    }
}

#[component]
fn AgentAuditLog(entries: Vec<String>) -> Element {
    rsx! {
        section { class: "agent-panel-section agent-audit-log",
            h3 { "Audit log" }
            if entries.is_empty() {
                div { class: "agent-audit-empty", "No agent events yet" }
            } else {
                ul {
                    for (index, entry) in entries.iter().enumerate() {
                        li { key: "agent-audit-{index}", "{entry}" }
                    }
                }
            }
        }
    }
}
