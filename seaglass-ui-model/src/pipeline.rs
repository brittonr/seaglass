//! UI-owned pipeline shell state.
//!
//! Durable pipeline specs must not own selection/display state. This module keeps
//! those shell concerns explicit for UI/viewmodel code while compatibility wrappers
//! migrate away from mixed `Pipeline` fields.

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PipelineUiState {
    selected_node_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PipelineUiStateError {
    #[error("pipeline UI state has no selected node")]
    MissingSelectedNode,
}

/// Shell that produced a selection/focus intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeSelectionOrigin {
    Mouse,
    Keyboard,
    Sidebar,
    Menu,
    CommandPalette,
    Agent,
}

/// Deterministic node selection/focus intent shared by UI shells and agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeSelectionIntent {
    SelectNode {
        node_id: String,
        origin: NodeSelectionOrigin,
    },
    Clear,
    ToggleNode {
        node_id: String,
        origin: NodeSelectionOrigin,
    },
    ExtendSelection {
        node_id: String,
        origin: NodeSelectionOrigin,
    },
    FocusOnly {
        node_id: String,
        origin: NodeSelectionOrigin,
    },
    NormalizeAfterDelete,
}

/// Pure selected/focused node state facts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeSelectionState {
    selected_node_ids: Vec<String>,
    focused_node_id: Option<String>,
}

impl NodeSelectionState {
    pub fn new(selected_node_ids: Vec<String>, focused_node_id: Option<String>) -> Self {
        Self {
            selected_node_ids,
            focused_node_id,
        }
    }

    pub fn single(selected_node_id: Option<String>) -> Self {
        let selected_node_ids = selected_node_id.iter().cloned().collect();
        Self {
            selected_node_ids,
            focused_node_id: selected_node_id,
        }
    }

    pub fn selected_node_ids(&self) -> &[String] {
        &self.selected_node_ids
    }

    pub fn focused_node_id(&self) -> Option<&str> {
        self.focused_node_id.as_deref()
    }

    pub fn primary_selected_node_id(&self) -> Option<&str> {
        self.selected_node_ids.first().map(String::as_str)
    }
}

/// Event fact emitted by the pure selection/focus core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeSelectionEvent {
    Selected,
    Cleared,
    ToggledOn,
    ToggledOff,
    Extended,
    Focused,
    NormalizedAfterDelete,
}

/// No-op/failure reasons returned before a shell mutates selection state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeSelectionNoopReason {
    EmptyNodeId,
    EmptyPipeline,
    MissingNodeId,
    DuplicateSelection,
    StaleAgentRequest,
    NoSelectionChanged,
}

/// Result of applying a selection/focus intent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeSelectionOutcome {
    Applied {
        state: NodeSelectionState,
        event: NodeSelectionEvent,
    },
    Noop {
        state: NodeSelectionState,
        reason: NodeSelectionNoopReason,
    },
}

fn no_selection_change(
    state: &NodeSelectionState,
    reason: NodeSelectionNoopReason,
) -> NodeSelectionOutcome {
    NodeSelectionOutcome::Noop {
        state: state.clone(),
        reason,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "known-node lookup uses iterator and owned string equality APIs unavailable as const"
    )
)]
fn known_node_contains(known_node_ids: &[String], node_id: &str) -> bool {
    known_node_ids.iter().any(|known| known == node_id)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "selection reason policy reads owned node collections through non-const APIs"
    )
)]
fn missing_node_reason(
    known_node_ids: &[String],
    origin: NodeSelectionOrigin,
) -> NodeSelectionNoopReason {
    if known_node_ids.is_empty() {
        return NodeSelectionNoopReason::EmptyPipeline;
    }

    if origin == NodeSelectionOrigin::Agent {
        return NodeSelectionNoopReason::StaleAgentRequest;
    }

    NodeSelectionNoopReason::MissingNodeId
}

fn validate_selection_target(
    state: &NodeSelectionState,
    known_node_ids: &[String],
    node_id: &str,
    origin: NodeSelectionOrigin,
) -> Result<String, NodeSelectionOutcome> {
    let trimmed = node_id.trim();
    if trimmed.is_empty() {
        return Err(no_selection_change(
            state,
            NodeSelectionNoopReason::EmptyNodeId,
        ));
    }

    if !known_node_contains(known_node_ids, trimmed) {
        return Err(no_selection_change(
            state,
            missing_node_reason(known_node_ids, origin),
        ));
    }

    Ok(trimmed.to_string())
}

fn applied(state: NodeSelectionState, event: NodeSelectionEvent) -> NodeSelectionOutcome {
    NodeSelectionOutcome::Applied { state, event }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "selection planning clones and constructs owned selection state through non-const APIs"
    )
)]
fn select_node_state(state: &NodeSelectionState, node_id: String) -> NodeSelectionOutcome {
    if state.selected_node_ids.as_slice() == [node_id.clone()]
        && state.focused_node_id.as_deref() == Some(node_id.as_str())
    {
        return no_selection_change(state, NodeSelectionNoopReason::DuplicateSelection);
    }

    applied(
        NodeSelectionState::new(vec![node_id.clone()], Some(node_id)),
        NodeSelectionEvent::Selected,
    )
}

fn clear_selection_state(state: &NodeSelectionState) -> NodeSelectionOutcome {
    if state.selected_node_ids.is_empty() && state.focused_node_id.is_none() {
        return no_selection_change(state, NodeSelectionNoopReason::NoSelectionChanged);
    }

    applied(NodeSelectionState::default(), NodeSelectionEvent::Cleared)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "toggle planning mutates cloned owned selection collections through non-const APIs"
    )
)]
fn toggle_node_state(state: &NodeSelectionState, node_id: String) -> NodeSelectionOutcome {
    let mut selected_node_ids = state.selected_node_ids.clone();
    if let Some(position) = selected_node_ids
        .iter()
        .position(|selected| selected == &node_id)
    {
        selected_node_ids.remove(position);
        let focused_node_id = if state.focused_node_id.as_deref() == Some(node_id.as_str()) {
            selected_node_ids.first().cloned()
        } else {
            state.focused_node_id.clone()
        };
        return applied(
            NodeSelectionState::new(selected_node_ids, focused_node_id),
            NodeSelectionEvent::ToggledOff,
        );
    }

    selected_node_ids.push(node_id.clone());
    applied(
        NodeSelectionState::new(selected_node_ids, Some(node_id)),
        NodeSelectionEvent::ToggledOn,
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "selection extension clones and appends owned node identifiers through non-const APIs"
    )
)]
fn extend_selection_state(state: &NodeSelectionState, node_id: String) -> NodeSelectionOutcome {
    if state
        .selected_node_ids
        .iter()
        .any(|selected| selected == &node_id)
    {
        return no_selection_change(state, NodeSelectionNoopReason::DuplicateSelection);
    }

    let mut selected_node_ids = state.selected_node_ids.clone();
    selected_node_ids.push(node_id.clone());
    applied(
        NodeSelectionState::new(selected_node_ids, Some(node_id)),
        NodeSelectionEvent::Extended,
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "focus planning clones owned selection state through non-const APIs"
    )
)]
fn focus_node_state(state: &NodeSelectionState, node_id: String) -> NodeSelectionOutcome {
    if state.focused_node_id.as_deref() == Some(node_id.as_str()) {
        return no_selection_change(state, NodeSelectionNoopReason::NoSelectionChanged);
    }

    applied(
        NodeSelectionState::new(state.selected_node_ids.clone(), Some(node_id)),
        NodeSelectionEvent::Focused,
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "post-delete normalization filters and clones owned selection collections"
    )
)]
fn normalize_after_delete_state(
    state: &NodeSelectionState,
    known_node_ids: &[String],
) -> NodeSelectionOutcome {
    let selected_node_ids: Vec<String> = state
        .selected_node_ids
        .iter()
        .filter(|selected| known_node_contains(known_node_ids, selected))
        .cloned()
        .collect();
    let focused_node_id = state
        .focused_node_id
        .as_ref()
        .filter(|focused| known_node_contains(known_node_ids, focused))
        .cloned()
        .or_else(|| selected_node_ids.first().cloned());
    let normalized = NodeSelectionState::new(selected_node_ids, focused_node_id);

    if normalized == *state {
        return no_selection_change(state, NodeSelectionNoopReason::NoSelectionChanged);
    }

    applied(normalized, NodeSelectionEvent::NormalizedAfterDelete)
}

/// Apply a node selection/focus intent using explicit current and known-node facts.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new selection intents must fail compilation until state-transition semantics are defined"
    )
)]
pub fn apply_node_selection_intent(
    state: &NodeSelectionState,
    known_node_ids: &[String],
    intent: NodeSelectionIntent,
) -> NodeSelectionOutcome {
    match intent {
        NodeSelectionIntent::SelectNode { node_id, origin } => {
            match validate_selection_target(state, known_node_ids, &node_id, origin) {
                Ok(node_id) => select_node_state(state, node_id),
                Err(outcome) => outcome,
            }
        }
        NodeSelectionIntent::Clear => clear_selection_state(state),
        NodeSelectionIntent::ToggleNode { node_id, origin } => {
            match validate_selection_target(state, known_node_ids, &node_id, origin) {
                Ok(node_id) => toggle_node_state(state, node_id),
                Err(outcome) => outcome,
            }
        }
        NodeSelectionIntent::ExtendSelection { node_id, origin } => {
            match validate_selection_target(state, known_node_ids, &node_id, origin) {
                Ok(node_id) => extend_selection_state(state, node_id),
                Err(outcome) => outcome,
            }
        }
        NodeSelectionIntent::FocusOnly { node_id, origin } => {
            match validate_selection_target(state, known_node_ids, &node_id, origin) {
                Ok(node_id) => focus_node_state(state, node_id),
                Err(outcome) => outcome,
            }
        }
        NodeSelectionIntent::NormalizeAfterDelete => {
            normalize_after_delete_state(state, known_node_ids)
        }
    }
}

impl PipelineUiState {
    pub const fn empty() -> Self {
        Self {
            selected_node_id: None,
        }
    }

    pub fn new(selected_node_id: Option<String>) -> Self {
        Self { selected_node_id }
    }

    pub fn selected_node_id(&self) -> Option<&str> {
        self.selected_node_id.as_deref()
    }

    pub fn select_node(&mut self, node_id: impl Into<String>) {
        self.selected_node_id = Some(node_id.into());
    }

    pub fn clear_selection(&mut self) {
        self.selected_node_id = None;
    }

    pub fn require_selected_node_id(&self) -> Result<&str, PipelineUiStateError> {
        self.selected_node_id()
            .ok_or(PipelineUiStateError::MissingSelectedNode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODE_A: &str = "node-a";
    const NODE_B: &str = "node-b";
    const NODE_C: &str = "node-c";
    const MISSING_NODE: &str = "missing-node";
    const EMPTY_NODE: &str = "";

    fn known_nodes() -> Vec<String> {
        vec![NODE_A.to_string(), NODE_B.to_string(), NODE_C.to_string()]
    }

    fn selected_state() -> NodeSelectionState {
        NodeSelectionState::new(vec![NODE_A.to_string()], Some(NODE_A.to_string()))
    }

    fn select_intent(node_id: &str, origin: NodeSelectionOrigin) -> NodeSelectionIntent {
        NodeSelectionIntent::SelectNode {
            node_id: node_id.to_string(),
            origin,
        }
    }

    fn toggle_intent(node_id: &str) -> NodeSelectionIntent {
        NodeSelectionIntent::ToggleNode {
            node_id: node_id.to_string(),
            origin: NodeSelectionOrigin::Mouse,
        }
    }

    fn extend_intent(node_id: &str) -> NodeSelectionIntent {
        NodeSelectionIntent::ExtendSelection {
            node_id: node_id.to_string(),
            origin: NodeSelectionOrigin::Keyboard,
        }
    }

    fn focus_intent(node_id: &str) -> NodeSelectionIntent {
        NodeSelectionIntent::FocusOnly {
            node_id: node_id.to_string(),
            origin: NodeSelectionOrigin::Sidebar,
        }
    }

    #[test]
    fn mouse_keyboard_sidebar_and_agent_select_equivalent_node() {
        let known = known_nodes();
        let empty = NodeSelectionState::default();
        let origins = [
            NodeSelectionOrigin::Mouse,
            NodeSelectionOrigin::Keyboard,
            NodeSelectionOrigin::Sidebar,
            NodeSelectionOrigin::Agent,
        ];

        for origin in origins {
            let outcome =
                apply_node_selection_intent(&empty, &known, select_intent(NODE_A, origin));

            assert_eq!(
                outcome,
                NodeSelectionOutcome::Applied {
                    state: selected_state(),
                    event: NodeSelectionEvent::Selected,
                }
            );
        }
    }

    #[test]
    fn clear_toggle_extend_focus_and_normalize_are_deterministic() {
        let known = known_nodes();
        let selected = selected_state();

        let cleared = apply_node_selection_intent(&selected, &known, NodeSelectionIntent::Clear);
        let toggled_on = apply_node_selection_intent(&selected, &known, toggle_intent(NODE_B));
        let extended = apply_node_selection_intent(&selected, &known, extend_intent(NODE_B));
        let focused = apply_node_selection_intent(&selected, &known, focus_intent(NODE_B));
        let stale = NodeSelectionState::new(
            vec![NODE_A.to_string(), MISSING_NODE.to_string()],
            Some(MISSING_NODE.to_string()),
        );
        let normalized =
            apply_node_selection_intent(&stale, &known, NodeSelectionIntent::NormalizeAfterDelete);

        assert_eq!(
            cleared,
            NodeSelectionOutcome::Applied {
                state: NodeSelectionState::default(),
                event: NodeSelectionEvent::Cleared,
            }
        );
        assert_eq!(
            toggled_on,
            NodeSelectionOutcome::Applied {
                state: NodeSelectionState::new(
                    vec![NODE_A.to_string(), NODE_B.to_string()],
                    Some(NODE_B.to_string()),
                ),
                event: NodeSelectionEvent::ToggledOn,
            }
        );
        assert_eq!(
            extended,
            NodeSelectionOutcome::Applied {
                state: NodeSelectionState::new(
                    vec![NODE_A.to_string(), NODE_B.to_string()],
                    Some(NODE_B.to_string()),
                ),
                event: NodeSelectionEvent::Extended,
            }
        );
        assert_eq!(
            focused,
            NodeSelectionOutcome::Applied {
                state: NodeSelectionState::new(vec![NODE_A.to_string()], Some(NODE_B.to_string())),
                event: NodeSelectionEvent::Focused,
            }
        );
        assert_eq!(
            normalized,
            NodeSelectionOutcome::Applied {
                state: selected,
                event: NodeSelectionEvent::NormalizedAfterDelete,
            }
        );
    }

    #[test]
    fn missing_empty_duplicate_and_stale_agent_requests_fail_closed() {
        let known = known_nodes();
        let selected = selected_state();
        let empty_known: Vec<String> = Vec::new();

        let empty_id = apply_node_selection_intent(
            &selected,
            &known,
            select_intent(EMPTY_NODE, NodeSelectionOrigin::Mouse),
        );
        let missing = apply_node_selection_intent(
            &selected,
            &known,
            select_intent(MISSING_NODE, NodeSelectionOrigin::Menu),
        );
        let empty_pipeline = apply_node_selection_intent(
            &selected,
            &empty_known,
            select_intent(NODE_A, NodeSelectionOrigin::Keyboard),
        );
        let duplicate = apply_node_selection_intent(
            &selected,
            &known,
            select_intent(NODE_A, NodeSelectionOrigin::Mouse),
        );
        let stale_agent = apply_node_selection_intent(
            &selected,
            &known,
            select_intent(MISSING_NODE, NodeSelectionOrigin::Agent),
        );

        assert_eq!(
            empty_id,
            NodeSelectionOutcome::Noop {
                state: selected.clone(),
                reason: NodeSelectionNoopReason::EmptyNodeId,
            }
        );
        assert_eq!(
            missing,
            NodeSelectionOutcome::Noop {
                state: selected.clone(),
                reason: NodeSelectionNoopReason::MissingNodeId,
            }
        );
        assert_eq!(
            empty_pipeline,
            NodeSelectionOutcome::Noop {
                state: selected.clone(),
                reason: NodeSelectionNoopReason::EmptyPipeline,
            }
        );
        assert_eq!(
            duplicate,
            NodeSelectionOutcome::Noop {
                state: selected.clone(),
                reason: NodeSelectionNoopReason::DuplicateSelection,
            }
        );
        assert_eq!(
            stale_agent,
            NodeSelectionOutcome::Noop {
                state: selected,
                reason: NodeSelectionNoopReason::StaleAgentRequest,
            }
        );
    }
}
