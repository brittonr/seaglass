#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::excessive_file_length,
        tigerstyle::underscore_in_module_filename,
        reason = "flow event model keeps UI-domain filename and pure event derivations together"
    )
)]
//! Pure flow event action derivations.
//!
//! Web shells own Dioxus events, radio state, and command execution. This module
//! owns deterministic action selection over minimal flow hit-test facts.

use crate::flow::interactions::FlowHitNode;
use seaglass_kernel::editor::PortRole;

type FlowEndpoint = crate::flow::types::FlowEndpoint;
type PortRef = crate::flow::types::PortRef;

/// Stable result of determining what action a click should perform on the flow canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StableFlowClickAction {
    /// User clicked on a node body.
    SelectNode(String),
    /// User clicked on a compatible port while a connection was in progress.
    CreateConnection {
        new_connecting_from: crate::flow::types::PendingPort,
        from_id: String,
        to_id: String,
    },
    /// User clicked on a port to start or update a pending connection.
    StartConnection {
        new_connecting_from: crate::flow::types::PendingPort,
    },
    /// User clicked empty canvas space.
    ClearConnection,
}

/// Compatibility result of determining what action a click should perform on the flow canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlowClickAction {
    /// User clicked on a node body.
    SelectNode(String),
    /// User clicked on a compatible port while a connection was in progress.
    CreateConnection {
        new_connecting_from: Option<(crate::flow::types::GraphNodeIndex, bool)>,
        from_id: String,
        to_id: String,
    },
    /// User clicked on a port to start or update a pending connection.
    StartConnection {
        new_connecting_from: Option<(crate::flow::types::GraphNodeIndex, bool)>,
    },
    /// User clicked empty canvas space.
    ClearConnection,
}

/// Explicit typed facts extracted by the web shell for a direct port click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StablePortClickInput {
    pub endpoint: FlowEndpoint,
    pub connecting_from: crate::flow::types::PendingPort,
    pub connecting_from_endpoint: Option<FlowEndpoint>,
}

/// Domain outcome for a direct port click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StablePortClickIntent {
    /// The clicked port cannot be mapped to a known rendered node.
    Ignore,
    /// Apply the returned state update and optional command dispatch.
    Apply(StablePortClickUpdate),
}

/// Visual state update and command dispatch decision for a valid direct port click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StablePortClickUpdate {
    pub new_connecting_from: crate::flow::types::PendingPort,
    pub connecting_from_unmatched: bool,
    pub connecting_from_role: Option<PortRole>,
    pub dispatch: PortClickDispatch,
}

/// Command dispatch mode selected by the pure direct-port-click core.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortClickDispatch {
    NoCommand,
    Standard { from_id: String, to_id: String },
    Unmatched { from_id: String, to_id: String },
    StandardJoin { from_id: String, to_id: String },
    UnmatchedJoin { from_id: String, to_id: String },
}

fn node_ordinal_for_id<N: FlowHitNode>(
    node_id: &str,
    nodes: &[N],
) -> Option<crate::flow::types::NodeOrdinal> {
    if node_id.is_empty() {
        return None;
    }

    for (node_index, node) in nodes.iter().enumerate() {
        if node.flow_id() == node_id {
            return u32::try_from(node_index)
                .ok()
                .map(crate::flow::types::NodeOrdinal::new);
        }
    }

    None
}

fn clicked_port_ref<N: FlowHitNode>(endpoint: &FlowEndpoint, nodes: &[N]) -> Option<PortRef> {
    node_ordinal_for_id(endpoint.node_id(), nodes)
        .map(|node| crate::flow::types::PortRef::new(node, endpoint.role().into()))
}

fn pending_endpoint<N: FlowHitNode>(
    pending: crate::flow::types::PendingPort,
    role: Option<PortRole>,
    was_unmatched_output: bool,
    nodes: &[N],
) -> Option<FlowEndpoint> {
    let port = pending?;
    let node_index = port.node().as_usize()?;
    let node = nodes.get(node_index)?;
    if let Some(role) = role {
        if crate::flow::types::PortKind::from(role) != port.kind() {
            return None;
        }
        return Some(FlowEndpoint::new(node.flow_id(), role));
    }
    let role = if port.is_output() {
        if was_unmatched_output {
            PortRole::UnmatchedOutput
        } else {
            PortRole::MatchedOutput
        }
    } else {
        PortRole::PrimaryInput
    };

    Some(FlowEndpoint::new(node.flow_id(), role))
}

/// Reconstruct a typed endpoint for legacy pending visual state.
pub fn endpoint_from_pending<N: FlowHitNode>(
    pending: crate::flow::types::PendingPort,
    role: Option<PortRole>,
    was_unmatched_output: bool,
    nodes: &[N],
) -> Option<FlowEndpoint> {
    pending_endpoint(pending, role, was_unmatched_output, nodes)
}

fn new_pending_endpoint(
    clicked_endpoint: &FlowEndpoint,
    clicked_ref: PortRef,
    previous_connecting_from: crate::flow::types::PendingPort,
    new_connecting_from: crate::flow::types::PendingPort,
    previous_endpoint: Option<FlowEndpoint>,
) -> Option<FlowEndpoint> {
    let pending = new_connecting_from?;

    if Some(pending) == previous_connecting_from {
        return previous_endpoint;
    }

    if pending == clicked_ref {
        return Some(clicked_endpoint.clone());
    }

    previous_endpoint
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "connection dispatch consumes owned endpoint plans and new payloads require explicit command mapping"
    )
)]
fn port_click_dispatch(
    source_endpoint: Option<FlowEndpoint>,
    target_endpoint: &FlowEndpoint,
) -> PortClickDispatch {
    let Some(source_endpoint) = source_endpoint else {
        return PortClickDispatch::NoCommand;
    };

    let Ok(intent) = crate::flow::types::flow_connection_intent(&source_endpoint, target_endpoint)
    else {
        return PortClickDispatch::NoCommand;
    };

    match crate::flow::types::command_payload_for_intent(&intent) {
        crate::flow::types::FlowConnectionCommandPayload::StandardPrimary { from_id, to_id } => {
            PortClickDispatch::Standard { from_id, to_id }
        }
        crate::flow::types::FlowConnectionCommandPayload::UnmatchedPrimary { from_id, to_id } => {
            PortClickDispatch::Unmatched { from_id, to_id }
        }
        crate::flow::types::FlowConnectionCommandPayload::StandardJoin { from_id, to_id } => {
            PortClickDispatch::StandardJoin { from_id, to_id }
        }
        crate::flow::types::FlowConnectionCommandPayload::UnmatchedJoin { from_id, to_id } => {
            PortClickDispatch::UnmatchedJoin { from_id, to_id }
        }
    }
}

/// Determine the domain intent for a direct port-element click using stable flow facts.
pub fn determine_stable_port_click_intent<N: FlowHitNode>(
    input: StablePortClickInput,
    nodes: &[N],
) -> StablePortClickIntent {
    debug_assert!(nodes.iter().all(|node| !node.flow_id().is_empty()));

    let Some(clicked_ref) = clicked_port_ref(&input.endpoint, nodes) else {
        return StablePortClickIntent::Ignore;
    };

    let previous_connecting_from = input.connecting_from;
    let previous_endpoint = input.connecting_from_endpoint.clone();
    let (new_connecting_from, legacy_connection) =
        crate::flow::interactions::handle_flow_port_connection(
            clicked_ref,
            input.connecting_from,
            nodes,
        );
    let new_endpoint = new_pending_endpoint(
        &input.endpoint,
        clicked_ref,
        previous_connecting_from,
        new_connecting_from,
        previous_endpoint,
    );
    let is_connecting_from_unmatched = matches!(
        new_endpoint
            .as_ref()
            .map(crate::flow::types::FlowEndpoint::role),
        Some(PortRole::UnmatchedOutput)
    );

    let dispatch = if legacy_connection.is_some() {
        let source = input.connecting_from_endpoint.as_ref();
        if input.endpoint.role().is_output() {
            port_click_dispatch(Some(input.endpoint.clone()), source.unwrap_or(&input.endpoint))
        } else {
            port_click_dispatch(input.connecting_from_endpoint, &input.endpoint)
        }
    } else {
        PortClickDispatch::NoCommand
    };

    StablePortClickIntent::Apply(StablePortClickUpdate {
        new_connecting_from,
        connecting_from_unmatched: is_connecting_from_unmatched,
        connecting_from_role: new_endpoint.as_ref().map(FlowEndpoint::role),
        dispatch,
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "compatibility conversion moves owned action data and new stable actions require explicit legacy mapping"
    )
)]
fn compatibility_action(action: StableFlowClickAction) -> FlowClickAction {
    match action {
        StableFlowClickAction::SelectNode(node_id) => FlowClickAction::SelectNode(node_id),
        StableFlowClickAction::CreateConnection {
            new_connecting_from,
            from_id,
            to_id,
        } => FlowClickAction::CreateConnection {
            new_connecting_from: crate::flow::adapter::graph::fact_to_pending(new_connecting_from),
            from_id,
            to_id,
        },
        StableFlowClickAction::StartConnection {
            new_connecting_from,
        } => FlowClickAction::StartConnection {
            new_connecting_from: crate::flow::adapter::graph::fact_to_pending(new_connecting_from),
        },
        StableFlowClickAction::ClearConnection => FlowClickAction::ClearConnection,
    }
}

/// Determine what action a canvas click should perform using stable flow facts.
///
/// Port hits are checked before node body hits because ports lie within node
/// bounds and would otherwise be shadowed by the node rectangle.
pub fn determine_stable_click_action<N: FlowHitNode>(
    click_pos: crate::flow::types::UiPoint,
    nodes: &[N],
    connecting_from: crate::flow::types::PendingPort,
) -> StableFlowClickAction {
    debug_assert!(click_pos.x.is_finite());
    debug_assert!(click_pos.y.is_finite());
    debug_assert!(nodes.iter().all(|node| !node.flow_id().is_empty()));

    if let Some(clicked_ref) = crate::flow::interactions::find_clicked_flow_port(click_pos, nodes) {
        let (new_connecting_from, connection_to_create) =
            crate::flow::interactions::handle_flow_port_connection(
                clicked_ref,
                connecting_from,
                nodes,
            );

        if let Some((from_id, to_id)) = connection_to_create {
            return StableFlowClickAction::CreateConnection {
                new_connecting_from,
                from_id,
                to_id,
            };
        }
        return StableFlowClickAction::StartConnection {
            new_connecting_from,
        };
    }

    if let Some(node_index) = crate::flow::interactions::find_clicked_node_ordinal(click_pos, nodes)
    {
        if let Some(node) = node_index.as_usize().and_then(|index| nodes.get(index)) {
            return StableFlowClickAction::SelectNode(node.flow_id().to_string());
        }
    }

    StableFlowClickAction::ClearConnection
}

/// Determine what action a canvas click should perform for legacy graph-index callers.
pub fn determine_click_action<N: FlowHitNode>(
    click_pos: crate::flow::types::UiPoint,
    nodes: &[N],
    connecting_from: Option<(crate::flow::types::GraphNodeIndex, bool)>,
) -> FlowClickAction {
    compatibility_action(determine_stable_click_action(
        click_pos,
        nodes,
        crate::flow::adapter::graph::pending_to_fact(connecting_from),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE_ID: &str = "source";
    const TARGET_ID: &str = "target";
    const SOURCE_INDEX: usize = 0;
    const TARGET_INDEX: usize = 1;
    const SOURCE_ORDINAL: u32 = 0;
    const TARGET_ORDINAL: u32 = 1;
    const INVALID_ORDINAL: u32 = 2;
    const UNKNOWN_ID: &str = "unknown";
    const EMPTY_ID: &str = "";
    const SOURCE_X: f32 = 40.0;
    const SOURCE_Y: f32 = 60.0;
    const TARGET_X: f32 = 320.0;
    const TARGET_Y: f32 = 60.0;
    const NODE_BODY_X_OFFSET: f32 = 24.0;
    const NODE_BODY_Y_OFFSET: f32 = 24.0;
    const EMPTY_X: f32 = 800.0;
    const EMPTY_Y: f32 = 500.0;

    fn nodes() -> Vec<crate::flow::interactions::FlowNodeView<'static>> {
        vec![
            crate::flow::interactions::FlowNodeView::from_top_left(
                SOURCE_ID,
                crate::flow::types::UiPoint::new(SOURCE_X, SOURCE_Y),
            ),
            crate::flow::interactions::FlowNodeView::from_top_left(
                TARGET_ID,
                crate::flow::types::UiPoint::new(TARGET_X, TARGET_Y),
            ),
        ]
    }

    fn source_output_port() -> crate::flow::types::PortRef {
        crate::flow::types::PortRef::new(
            crate::flow::types::NodeOrdinal::new(SOURCE_ORDINAL),
            crate::flow::types::PortKind::Output,
        )
    }

    fn target_output_port() -> crate::flow::types::PortRef {
        crate::flow::types::PortRef::new(
            crate::flow::types::NodeOrdinal::new(TARGET_ORDINAL),
            crate::flow::types::PortKind::Output,
        )
    }

    fn missing_source_output_port() -> crate::flow::types::PortRef {
        crate::flow::types::PortRef::new(
            crate::flow::types::NodeOrdinal::new(INVALID_ORDINAL),
            crate::flow::types::PortKind::Output,
        )
    }

    fn endpoint(node_id: &str, role: PortRole) -> FlowEndpoint {
        FlowEndpoint::new(node_id, role)
    }

    fn source_output_endpoint() -> FlowEndpoint {
        endpoint(SOURCE_ID, PortRole::MatchedOutput)
    }

    fn unmatched_source_endpoint() -> FlowEndpoint {
        endpoint(SOURCE_ID, PortRole::UnmatchedOutput)
    }

    fn target_input_endpoint() -> FlowEndpoint {
        endpoint(TARGET_ID, PortRole::PrimaryInput)
    }

    fn target_join_input_endpoint() -> FlowEndpoint {
        endpoint(TARGET_ID, PortRole::JoinInput)
    }

    fn port_click_input(
        endpoint: FlowEndpoint,
        connecting_from: crate::flow::types::PendingPort,
        connecting_from_endpoint: Option<FlowEndpoint>,
    ) -> StablePortClickInput {
        StablePortClickInput {
            endpoint,
            connecting_from,
            connecting_from_endpoint,
        }
    }

    #[test]
    fn stable_click_node_body_selects_node() {
        let nodes = nodes();
        let click = crate::flow::types::UiPoint::new(
            SOURCE_X + NODE_BODY_X_OFFSET,
            SOURCE_Y + NODE_BODY_Y_OFFSET,
        );

        let action = determine_stable_click_action(click, &nodes, None);

        assert_eq!(
            action,
            StableFlowClickAction::SelectNode(SOURCE_ID.to_string())
        );
    }

    #[test]
    fn click_node_body_selects_node() {
        let nodes = nodes();
        let click = crate::flow::types::UiPoint::new(
            SOURCE_X + NODE_BODY_X_OFFSET,
            SOURCE_Y + NODE_BODY_Y_OFFSET,
        );

        let action = determine_click_action(click, &nodes, None);

        assert_eq!(action, FlowClickAction::SelectNode(SOURCE_ID.to_string()));
    }

    #[test]
    fn stable_click_output_port_starts_connection_before_node_hit() {
        let nodes = nodes();
        let click = nodes[SOURCE_INDEX].output_port;

        let action = determine_stable_click_action(click, &nodes, None);

        assert_eq!(
            action,
            StableFlowClickAction::StartConnection {
                new_connecting_from: Some(crate::flow::types::PortRef::new(
                    crate::flow::types::NodeOrdinal::new(SOURCE_ORDINAL),
                    crate::flow::types::PortKind::Output,
                ))
            }
        );
    }

    #[test]
    fn click_output_port_starts_connection_before_node_hit() {
        let nodes = nodes();
        let click = nodes[SOURCE_INDEX].output_port;

        let action = determine_click_action(click, &nodes, None);

        assert_eq!(
            action,
            FlowClickAction::StartConnection {
                new_connecting_from: Some((
                    crate::flow::types::GraphNodeIndex::new(SOURCE_INDEX),
                    true,
                ))
            }
        );
    }

    #[test]
    fn click_compatible_port_creates_connection() {
        let nodes = nodes();
        let click = nodes[TARGET_INDEX].input_port;
        let connecting_from = Some((crate::flow::types::GraphNodeIndex::new(SOURCE_INDEX), true));

        let action = determine_click_action(click, &nodes, connecting_from);

        assert_eq!(
            action,
            FlowClickAction::CreateConnection {
                new_connecting_from: None,
                from_id: SOURCE_ID.to_string(),
                to_id: TARGET_ID.to_string(),
            }
        );
    }

    #[test]
    fn stable_click_same_kind_port_keeps_existing_connection_start() {
        let nodes = nodes();
        let click = nodes[TARGET_INDEX].output_port;
        let connecting_from = Some(crate::flow::types::PortRef::new(
            crate::flow::types::NodeOrdinal::new(SOURCE_ORDINAL),
            crate::flow::types::PortKind::Output,
        ));

        let action = determine_stable_click_action(click, &nodes, connecting_from);

        assert_eq!(
            action,
            StableFlowClickAction::StartConnection {
                new_connecting_from: connecting_from
            }
        );
    }

    #[test]
    fn stable_click_with_missing_pending_source_clears_without_connection() {
        let nodes = nodes();
        let click = nodes[TARGET_INDEX].input_port;
        let connecting_from = Some(crate::flow::types::PortRef::new(
            crate::flow::types::NodeOrdinal::new(INVALID_ORDINAL),
            crate::flow::types::PortKind::Output,
        ));

        let action = determine_stable_click_action(click, &nodes, connecting_from);

        assert_eq!(
            action,
            StableFlowClickAction::StartConnection {
                new_connecting_from: None
            }
        );
    }

    #[test]
    fn click_same_kind_port_keeps_existing_connection_start() {
        let nodes = nodes();
        let click = nodes[TARGET_INDEX].output_port;
        let connecting_from = Some((crate::flow::types::GraphNodeIndex::new(SOURCE_INDEX), true));

        let action = determine_click_action(click, &nodes, connecting_from);

        assert_eq!(
            action,
            FlowClickAction::StartConnection {
                new_connecting_from: connecting_from
            }
        );
    }

    #[test]
    fn stable_port_click_output_starts_connection() {
        let nodes = nodes();
        let action = determine_stable_port_click_intent(
            port_click_input(source_output_endpoint(), None, None),
            &nodes,
        );

        assert_eq!(
            action,
            StablePortClickIntent::Apply(StablePortClickUpdate {
                new_connecting_from: Some(source_output_port()),
                connecting_from_unmatched: false,
                connecting_from_role: Some(PortRole::MatchedOutput),
                dispatch: PortClickDispatch::NoCommand,
            })
        );
    }

    #[test]
    fn stable_port_click_unmatched_output_starts_unmatched_connection() {
        let nodes = nodes();
        let action = determine_stable_port_click_intent(
            port_click_input(unmatched_source_endpoint(), None, None),
            &nodes,
        );

        assert_eq!(
            action,
            StablePortClickIntent::Apply(StablePortClickUpdate {
                new_connecting_from: Some(source_output_port()),
                connecting_from_unmatched: true,
                connecting_from_role: Some(PortRole::UnmatchedOutput),
                dispatch: PortClickDispatch::NoCommand,
            })
        );
    }

    #[test]
    fn stable_port_click_completes_standard_connection() {
        let nodes = nodes();
        let action = determine_stable_port_click_intent(
            port_click_input(
                target_input_endpoint(),
                Some(source_output_port()),
                Some(source_output_endpoint()),
            ),
            &nodes,
        );

        assert_eq!(
            action,
            StablePortClickIntent::Apply(StablePortClickUpdate {
                new_connecting_from: None,
                connecting_from_unmatched: false,
                connecting_from_role: None,
                dispatch: PortClickDispatch::Standard {
                    from_id: SOURCE_ID.to_string(),
                    to_id: TARGET_ID.to_string(),
                },
            })
        );
    }

    #[test]
    fn stable_port_click_completes_standard_join_connection() {
        let nodes = nodes();
        let action = determine_stable_port_click_intent(
            port_click_input(
                target_join_input_endpoint(),
                Some(source_output_port()),
                Some(source_output_endpoint()),
            ),
            &nodes,
        );

        assert_eq!(
            action,
            StablePortClickIntent::Apply(StablePortClickUpdate {
                new_connecting_from: None,
                connecting_from_unmatched: false,
                connecting_from_role: None,
                dispatch: PortClickDispatch::StandardJoin {
                    from_id: SOURCE_ID.to_string(),
                    to_id: TARGET_ID.to_string(),
                },
            })
        );
    }

    #[test]
    fn stable_port_click_completes_unmatched_join_connection() {
        let nodes = nodes();
        let action = determine_stable_port_click_intent(
            port_click_input(
                target_join_input_endpoint(),
                Some(source_output_port()),
                Some(unmatched_source_endpoint()),
            ),
            &nodes,
        );

        assert_eq!(
            action,
            StablePortClickIntent::Apply(StablePortClickUpdate {
                new_connecting_from: None,
                connecting_from_unmatched: false,
                connecting_from_role: None,
                dispatch: PortClickDispatch::UnmatchedJoin {
                    from_id: SOURCE_ID.to_string(),
                    to_id: TARGET_ID.to_string(),
                },
            })
        );
    }

    #[test]
    fn stable_port_click_completes_unmatched_connection() {
        let nodes = nodes();
        let action = determine_stable_port_click_intent(
            port_click_input(
                target_input_endpoint(),
                Some(source_output_port()),
                Some(unmatched_source_endpoint()),
            ),
            &nodes,
        );

        assert_eq!(
            action,
            StablePortClickIntent::Apply(StablePortClickUpdate {
                new_connecting_from: None,
                connecting_from_unmatched: false,
                connecting_from_role: None,
                dispatch: PortClickDispatch::Unmatched {
                    from_id: SOURCE_ID.to_string(),
                    to_id: TARGET_ID.to_string(),
                },
            })
        );
    }

    #[test]
    fn stable_port_click_same_direction_keeps_pending_without_dispatch() {
        let nodes = nodes();
        let action = determine_stable_port_click_intent(
            port_click_input(
                endpoint(TARGET_ID, PortRole::MatchedOutput),
                Some(source_output_port()),
                Some(source_output_endpoint()),
            ),
            &nodes,
        );

        assert_eq!(
            action,
            StablePortClickIntent::Apply(StablePortClickUpdate {
                new_connecting_from: Some(source_output_port()),
                connecting_from_unmatched: false,
                connecting_from_role: Some(PortRole::MatchedOutput),
                dispatch: PortClickDispatch::NoCommand,
            })
        );
    }

    #[test]
    fn stable_port_click_same_direction_unmatched_does_not_relabel_pending_source() {
        let nodes = nodes();
        let action = determine_stable_port_click_intent(
            port_click_input(
                unmatched_source_endpoint(),
                Some(target_output_port()),
                Some(endpoint(TARGET_ID, PortRole::MatchedOutput)),
            ),
            &nodes,
        );

        assert_eq!(
            action,
            StablePortClickIntent::Apply(StablePortClickUpdate {
                new_connecting_from: Some(target_output_port()),
                connecting_from_unmatched: false,
                connecting_from_role: Some(PortRole::MatchedOutput),
                dispatch: PortClickDispatch::NoCommand,
            })
        );
    }
    #[test]
    fn join_input_starts_pending_and_completes_when_output_clicked_second() {
        let nodes = nodes();
        let started = determine_stable_port_click_intent(
            port_click_input(target_join_input_endpoint(), None, None),
            &nodes,
        );
        assert_eq!(
            started,
            StablePortClickIntent::Apply(StablePortClickUpdate {
                new_connecting_from: Some(crate::flow::types::PortRef::new(
                    crate::flow::types::NodeOrdinal::new(TARGET_INDEX as u32),
                    crate::flow::types::PortKind::Input,
                )),
                connecting_from_unmatched: false,
                connecting_from_role: Some(PortRole::JoinInput),
                dispatch: PortClickDispatch::NoCommand,
            })
        );
        let StablePortClickIntent::Apply(update) = started else {
            panic!("Join input must start a pending connection");
        };
        let pending = update.new_connecting_from;
        let completed = determine_stable_port_click_intent(
            port_click_input(unmatched_source_endpoint(), pending, Some(target_join_input_endpoint())),
            &nodes,
        );
        assert_eq!(
            completed,
            StablePortClickIntent::Apply(StablePortClickUpdate {
                new_connecting_from: None,
                connecting_from_unmatched: false,
                connecting_from_role: None,
                dispatch: PortClickDispatch::UnmatchedJoin {
                    from_id: SOURCE_ID.to_string(),
                    to_id: TARGET_ID.to_string(),
                },
            })
        );
    }


    #[test]
    fn stable_port_click_unknown_node_is_noop() {
        let nodes = nodes();
        let action = determine_stable_port_click_intent(
            port_click_input(
                endpoint(UNKNOWN_ID, PortRole::MatchedOutput),
                None,
                None,
            ),
            &nodes,
        );

        assert_eq!(action, StablePortClickIntent::Ignore);
    }

    #[test]
    fn stable_port_click_empty_node_id_is_noop() {
        let nodes = nodes();
        let action = determine_stable_port_click_intent(
            port_click_input(endpoint(EMPTY_ID, PortRole::MatchedOutput), None, None),
            &nodes,
        );

        assert_eq!(action, StablePortClickIntent::Ignore);
    }

    #[test]
    fn stable_port_click_unmatched_unknown_node_is_noop() {
        let nodes = nodes();
        let action = determine_stable_port_click_intent(
            port_click_input(
                endpoint(UNKNOWN_ID, PortRole::UnmatchedOutput),
                None,
                None,
            ),
            &nodes,
        );

        assert_eq!(action, StablePortClickIntent::Ignore);
    }

    #[test]
    fn stable_port_click_missing_pending_source_clears_without_dispatch() {
        let nodes = nodes();
        let action = determine_stable_port_click_intent(
            port_click_input(
                target_input_endpoint(),
                Some(missing_source_output_port()),
                Some(unmatched_source_endpoint()),
            ),
            &nodes,
        );

        assert_eq!(
            action,
            StablePortClickIntent::Apply(StablePortClickUpdate {
                new_connecting_from: None,
                connecting_from_unmatched: false,
                connecting_from_role: None,
                dispatch: PortClickDispatch::NoCommand,
            })
        );
    }

    #[test]
    fn click_empty_space_clears_connection() {
        let nodes = nodes();
        let click = crate::flow::types::UiPoint::new(EMPTY_X, EMPTY_Y);

        let action = determine_click_action(click, &nodes, None);

        assert_eq!(action, FlowClickAction::ClearConnection);
    }
}
