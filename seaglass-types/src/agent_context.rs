//! Structured selected-node context for agent planning.
//!
//! This is a deterministic DTO/presenter layer. Host shells provide raw node,
//! graph, permission, and artifact facts; this module redacts and validates
//! them before exposing semantic context for agents.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

const MAX_CONTEXT_SUMMARY_CHARS: usize = 128;
const REDACTED_VALUE: &str = "[redacted]";
const UNKNOWN_VALUE: &str = "unknown";
const CREDENTIAL_MARKERS: [&str; 6] = [
    "password=",
    "token=",
    "secret=",
    "apikey=",
    "api_key=",
    "bearer ",
];

/// Raw observation input.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentNodeContextInput {
    pub selected_node_id: Option<String>,
    pub nodes: Vec<AgentNodeFact>,
    pub edges: Vec<AgentNodeEdgeFact>,
    pub permissions: AgentNodeContextPermissions,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentNodeFact {
    pub node_id: String,
    pub name: String,
    pub transformations: Vec<String>,
    pub validations: Vec<String>,
    pub diagnostics: Vec<String>,
    pub provenance: Vec<String>,
    pub artifact_handles: Vec<AgentArtifactHandle>,
    pub action_hints: Vec<AgentNodeActionHint>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentNodeEdgeFact {
    pub source_node_id: String,
    pub target_node_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentArtifactHandle {
    pub label: String,
    pub handle: String,
    pub redacted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentNodeActionHint {
    pub action: AgentNodeAction,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AgentNodeAction {
    InspectSchema,
    RunNode,
    ValidateNode,
    ExplainDiagnostics,
    OpenArtifact,
    EditTransformations,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentNodeContextPermissions {
    pub allow_run: bool,
    pub allow_validate: bool,
    pub allow_open_artifact: bool,
    pub allow_edit: bool,
}

/// Redacted semantic node context for agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentNodeContext {
    pub node_id: String,
    pub name: String,
    pub transformations: Vec<String>,
    pub validations: Vec<String>,
    pub upstream_node_ids: Vec<String>,
    pub downstream_node_ids: Vec<String>,
    pub diagnostics: Vec<String>,
    pub provenance: Vec<String>,
    pub artifact_handles: Vec<AgentArtifactHandle>,
    pub action_hints: Vec<AgentNodeActionHint>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum AgentNodeContextError {
    #[error("no node is selected")]
    NoSelection,
    #[error("selected node is missing: {node_id}")]
    MissingNode { node_id: String },
    #[error("selected node id is stale: {node_id}")]
    StaleSelection { node_id: String },
    #[error("agent node action is not supported: {action:?}")]
    UnsupportedAction { action: AgentNodeAction },
    #[error("agent node action is denied: {action:?}")]
    PermissionDenied { action: AgentNodeAction },
}

fn has_credential_marker(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    CREDENTIAL_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
}

fn looks_like_full_path(value: &str) -> bool {
    value.starts_with('/') || value.contains(":\\")
}

fn truncate(value: &str) -> String {
    if value.chars().count() <= MAX_CONTEXT_SUMMARY_CHARS {
        return value.to_string();
    }

    let mut truncated: String = value.chars().take(MAX_CONTEXT_SUMMARY_CHARS).collect();
    truncated.push('…');
    truncated
}

fn redact_summary(value: &str) -> String {
    if value.trim().is_empty() {
        UNKNOWN_VALUE.to_string()
    } else if has_credential_marker(value) || looks_like_full_path(value) {
        REDACTED_VALUE.to_string()
    } else {
        truncate(value)
    }
}

fn redacted_list(values: &[String]) -> Vec<String> {
    values.iter().map(|value| redact_summary(value)).collect()
}

fn redacted_artifacts(artifacts: &[AgentArtifactHandle]) -> Vec<AgentArtifactHandle> {
    artifacts
        .iter()
        .map(|artifact| {
            if artifact.redacted
                || has_credential_marker(&artifact.handle)
                || looks_like_full_path(&artifact.handle)
            {
                AgentArtifactHandle {
                    label: redact_summary(&artifact.label),
                    handle: REDACTED_VALUE.to_string(),
                    redacted: true,
                }
            } else {
                AgentArtifactHandle {
                    label: redact_summary(&artifact.label),
                    handle: redact_summary(&artifact.handle),
                    redacted: false,
                }
            }
        })
        .collect()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "slice iteration and missing-node allocation are not const on the pinned compiler"
    )
)]
fn selected_node<'a>(
    selected_node_id: &str,
    nodes: &'a [AgentNodeFact],
) -> Result<&'a AgentNodeFact, AgentNodeContextError> {
    nodes
        .iter()
        .find(|node| node.node_id == selected_node_id)
        .ok_or_else(|| AgentNodeContextError::MissingNode {
            node_id: selected_node_id.to_string(),
        })
}

fn node_id_set(nodes: &[AgentNodeFact]) -> BTreeSet<String> {
    nodes.iter().map(|node| node.node_id.clone()).collect()
}

fn dependency_ids(
    selected_node_id: &str,
    edges: &[AgentNodeEdgeFact],
    known_nodes: &BTreeSet<String>,
    incoming: bool,
) -> Vec<String> {
    let mut ids = BTreeSet::new();
    for edge in edges {
        let candidate = if incoming && edge.target_node_id == selected_node_id {
            Some(&edge.source_node_id)
        } else if !incoming && edge.source_node_id == selected_node_id {
            Some(&edge.target_node_id)
        } else {
            None
        };

        if let Some(node_id) = candidate {
            if known_nodes.contains(node_id) {
                ids.insert(node_id.clone());
            }
        }
    }

    ids.into_iter().collect()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "agent action admission is exhaustive so new actions require an explicit permission policy"
    )
)]
const fn action_allowed(
    action: AgentNodeAction,
    permissions: &AgentNodeContextPermissions,
) -> bool {
    match action {
        AgentNodeAction::InspectSchema | AgentNodeAction::ExplainDiagnostics => true,
        AgentNodeAction::RunNode => permissions.allow_run,
        AgentNodeAction::ValidateNode => permissions.allow_validate,
        AgentNodeAction::OpenArtifact => permissions.allow_open_artifact,
        AgentNodeAction::EditTransformations => permissions.allow_edit,
    }
}

fn supported_action(action: AgentNodeAction) -> bool {
    matches!(
        action,
        AgentNodeAction::InspectSchema
            | AgentNodeAction::RunNode
            | AgentNodeAction::ValidateNode
            | AgentNodeAction::ExplainDiagnostics
            | AgentNodeAction::OpenArtifact
            | AgentNodeAction::EditTransformations
    )
}

fn redacted_actions(
    actions: &[AgentNodeActionHint],
    permissions: &AgentNodeContextPermissions,
) -> Result<Vec<AgentNodeActionHint>, AgentNodeContextError> {
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();

    for hint in actions {
        if !supported_action(hint.action) {
            return Err(AgentNodeContextError::UnsupportedAction {
                action: hint.action,
            });
        }

        if !action_allowed(hint.action, permissions) {
            return Err(AgentNodeContextError::PermissionDenied {
                action: hint.action,
            });
        }

        if seen.insert(hint.action) {
            result.push(AgentNodeActionHint {
                action: hint.action,
                label: redact_summary(&hint.label),
            });
        }
    }

    result.sort_by(|left, right| {
        left.action
            .cmp(&right.action)
            .then(left.label.cmp(&right.label))
    });
    Ok(result)
}

/// Build semantic selected-node context for agent observation/planning.
pub fn build_agent_node_context(
    input: AgentNodeContextInput,
) -> Result<AgentNodeContext, AgentNodeContextError> {
    let Some(selected_node_id) = input.selected_node_id else {
        return Err(AgentNodeContextError::NoSelection);
    };

    if selected_node_id.trim().is_empty() {
        return Err(AgentNodeContextError::StaleSelection {
            node_id: selected_node_id,
        });
    }

    let selected = selected_node(&selected_node_id, &input.nodes)?;
    let known_nodes = node_id_set(&input.nodes);
    let upstream_node_ids = dependency_ids(&selected_node_id, &input.edges, &known_nodes, true);
    let downstream_node_ids = dependency_ids(&selected_node_id, &input.edges, &known_nodes, false);

    Ok(AgentNodeContext {
        node_id: selected.node_id.clone(),
        name: redact_summary(&selected.name),
        transformations: redacted_list(&selected.transformations),
        validations: redacted_list(&selected.validations),
        upstream_node_ids,
        downstream_node_ids,
        diagnostics: redacted_list(&selected.diagnostics),
        provenance: redacted_list(&selected.provenance),
        artifact_handles: redacted_artifacts(&selected.artifact_handles),
        action_hints: redacted_actions(&selected.action_hints, &input.permissions)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODE_A: &str = "node-a";
    const NODE_B: &str = "node-b";
    const NODE_C: &str = "node-c";
    const MISSING_NODE: &str = "missing-node";
    const NODE_NAME: &str = "Normalize customer data";
    const TRANSFORM: &str = "TrimWhitespace";
    const VALIDATION: &str = "required customer_id";
    const DIAGNOSTIC: &str = "validation passed";
    const PROVENANCE: &str = "cache hit receipt-a";
    const ARTIFACT_LABEL: &str = "sample output";
    const ARTIFACT_HANDLE: &str = "artifact://node-a/output";

    fn node(node_id: &str) -> AgentNodeFact {
        AgentNodeFact {
            node_id: node_id.to_string(),
            name: NODE_NAME.to_string(),
            transformations: vec![TRANSFORM.to_string()],
            validations: vec![VALIDATION.to_string()],
            diagnostics: vec![DIAGNOSTIC.to_string()],
            provenance: vec![PROVENANCE.to_string()],
            artifact_handles: vec![AgentArtifactHandle {
                label: ARTIFACT_LABEL.to_string(),
                handle: ARTIFACT_HANDLE.to_string(),
                redacted: false,
            }],
            action_hints: vec![
                AgentNodeActionHint {
                    action: AgentNodeAction::InspectSchema,
                    label: "inspect schema".to_string(),
                },
                AgentNodeActionHint {
                    action: AgentNodeAction::RunNode,
                    label: "run node".to_string(),
                },
                AgentNodeActionHint {
                    action: AgentNodeAction::ValidateNode,
                    label: "validate node".to_string(),
                },
                AgentNodeActionHint {
                    action: AgentNodeAction::OpenArtifact,
                    label: "open artifact".to_string(),
                },
            ],
        }
    }

    fn input() -> AgentNodeContextInput {
        AgentNodeContextInput {
            selected_node_id: Some(NODE_A.to_string()),
            nodes: vec![node(NODE_A), node(NODE_B), node(NODE_C)],
            edges: vec![
                AgentNodeEdgeFact {
                    source_node_id: NODE_B.to_string(),
                    target_node_id: NODE_A.to_string(),
                },
                AgentNodeEdgeFact {
                    source_node_id: NODE_A.to_string(),
                    target_node_id: NODE_C.to_string(),
                },
            ],
            permissions: AgentNodeContextPermissions {
                allow_run: true,
                allow_validate: true,
                allow_open_artifact: true,
                allow_edit: false,
            },
        }
    }

    #[test]
    fn builds_selected_node_context_with_dependencies_artifacts_and_actions() {
        let context = build_agent_node_context(input()).expect("node context");

        assert_eq!(context.node_id, NODE_A);
        assert_eq!(context.name, NODE_NAME);
        assert_eq!(context.transformations, vec![TRANSFORM.to_string()]);
        assert_eq!(context.validations, vec![VALIDATION.to_string()]);
        assert_eq!(context.upstream_node_ids, vec![NODE_B.to_string()]);
        assert_eq!(context.downstream_node_ids, vec![NODE_C.to_string()]);
        assert_eq!(context.diagnostics, vec![DIAGNOSTIC.to_string()]);
        assert_eq!(context.provenance, vec![PROVENANCE.to_string()]);
        assert_eq!(context.artifact_handles[0].handle, ARTIFACT_HANDLE);
        assert_eq!(context.action_hints.len(), 4);
    }

    #[test]
    fn redacts_artifacts_credentials_full_paths_and_oversized_summaries() {
        let mut input = input();
        input.nodes[0].name = "x".repeat(MAX_CONTEXT_SUMMARY_CHARS + 1);
        input.nodes[0].artifact_handles = vec![
            AgentArtifactHandle {
                label: ARTIFACT_LABEL.to_string(),
                handle: "/home/user/private.csv".to_string(),
                redacted: false,
            },
            AgentArtifactHandle {
                label: "token=secret".to_string(),
                handle: "artifact://safe".to_string(),
                redacted: true,
            },
        ];
        input.nodes[0].diagnostics = vec!["password=secret".to_string()];

        let context = build_agent_node_context(input).expect("node context");

        assert!(context.name.ends_with('…'));
        assert_eq!(context.artifact_handles[0].handle, REDACTED_VALUE);
        assert!(context.artifact_handles[0].redacted);
        assert_eq!(context.artifact_handles[1].label, REDACTED_VALUE);
        assert_eq!(context.diagnostics, vec![REDACTED_VALUE.to_string()]);
    }

    #[test]
    fn rejects_no_selection_stale_selection_missing_node_and_denied_actions() {
        let mut no_selection = input();
        no_selection.selected_node_id = None;
        let mut stale = input();
        stale.selected_node_id = Some(String::new());
        let mut missing = input();
        missing.selected_node_id = Some(MISSING_NODE.to_string());
        let mut denied = input();
        denied.permissions.allow_run = false;

        assert_eq!(
            build_agent_node_context(no_selection),
            Err(AgentNodeContextError::NoSelection)
        );
        assert_eq!(
            build_agent_node_context(stale),
            Err(AgentNodeContextError::StaleSelection {
                node_id: String::new(),
            })
        );
        assert_eq!(
            build_agent_node_context(missing),
            Err(AgentNodeContextError::MissingNode {
                node_id: MISSING_NODE.to_string(),
            })
        );
        assert_eq!(
            build_agent_node_context(denied),
            Err(AgentNodeContextError::PermissionDenied {
                action: AgentNodeAction::RunNode,
            })
        );
    }
}
