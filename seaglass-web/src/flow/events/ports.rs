//! Direct port click handling for the flow canvas.
//!
//! Imperative shell: reads Dioxus/radio state, delegates port-click decisions to
//! the UI-model domain intent core, then applies visual state and command effects.

use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;
use seaglass_ui_model::flow::event_model::{
    determine_stable_port_click_intent, endpoint_from_pending, PortClickDispatch,
    StablePortClickInput, StablePortClickIntent, StablePortClickUpdate,
};

/// Handle a direct click on a port element.
///
/// This replaces coordinate-based port detection when the port HTML element
/// fires its own onclick handler with the node ID and port type.
pub(super) fn handle_click_event(
    endpoint: seaglass_ui_model::flow::types::FlowEndpoint,
    visual_state: Signal<crate::flow::state::VisualGraphState>,
    mut global_radio: Radio<Pipeline, crate::models::DataChannel>,
    mut command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    debug_assert_ne!(endpoint.node_id().len(), 0);

    let state = visual_state();
    let connecting_from =
        seaglass_ui_model::flow::adapter::graph::pending_to_fact(state.connecting_from);
    let connecting_from_unmatched = state.connecting_from_unmatched;
    let connecting_from_role = state.connecting_from_role;
    drop(state);

    let pipeline = global_radio.read();
    if !pipeline
        .pipeline
        .iter()
        .any(|node| node.id == endpoint.node_id() && super::port_available(node, endpoint.role()))
    {
        return;
    }
    let input = StablePortClickInput {
        endpoint,
        connecting_from,
        connecting_from_endpoint: endpoint_from_pending(
            connecting_from,
            connecting_from_role,
            connecting_from_unmatched,
            &pipeline.pipeline,
        ),
    };
    let intent = determine_stable_port_click_intent(input, &pipeline.pipeline);
    drop(pipeline);

    apply_port_click_intent(
        intent,
        visual_state,
        &mut global_radio,
        &mut command_history_radio,
    );
}

fn apply_port_click_intent(
    intent: StablePortClickIntent,
    visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: &mut Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    match intent {
        StablePortClickIntent::Ignore => {}
        StablePortClickIntent::Apply(update) => {
            apply_port_click_update(update, visual_state, global_radio, command_history_radio);
        }
    }
}

fn apply_port_click_update(
    update: StablePortClickUpdate,
    visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: &mut Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    update_connection_state(
        visual_state,
        update.new_connecting_from,
        update.connecting_from_unmatched,
        update.connecting_from_role,
    );
    dispatch_connection(update.dispatch, global_radio, command_history_radio);
}

fn update_connection_state(
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    new_connecting_from: seaglass_ui_model::flow::types::PendingPort,
    connecting_from_unmatched: bool,
    connecting_from_role: Option<seaglass_kernel::editor::PortRole>,
) {
    debug_assert!(visual_state().zoom.is_finite());
    debug_assert!(visual_state().pan_x.is_finite());

    let mut state = visual_state.write();
    state.connecting_from =
        seaglass_ui_model::flow::adapter::graph::fact_to_pending(new_connecting_from);
    state.connecting_from_unmatched = connecting_from_unmatched;
    state.connecting_from_role = connecting_from_role;
    state.keyboard_connect_candidate = None;
}

fn dispatch_connection(
    dispatch: PortClickDispatch,
    global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: &mut Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    match dispatch {
        PortClickDispatch::NoCommand => {}
        PortClickDispatch::Standard { from_id, to_id } => {
            dispatch_standard_connection(from_id, to_id, global_radio, command_history_radio);
        }
        PortClickDispatch::Unmatched { from_id, to_id } => {
            dispatch_unmatched_connection(from_id, to_id, global_radio, command_history_radio);
        }
        PortClickDispatch::StandardJoin { from_id, to_id } => {
            dispatch_join_connection(from_id, to_id, false, global_radio, command_history_radio);
        }
        PortClickDispatch::UnmatchedJoin { from_id, to_id } => {
            dispatch_join_connection(from_id, to_id, true, global_radio, command_history_radio);
        }
    }
}

fn dispatch_standard_connection(
    from_id: String,
    to_id: String,
    global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: &mut Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    debug_assert_ne!(from_id.len(), 0);
    debug_assert_ne!(to_id.len(), 0);
    debug_assert!(from_id.len() <= from_id.capacity());
    debug_assert!(to_id.len() <= to_id.capacity());

    if let Err(e) = crate::services::command_integration::create_connection_with_command(
        from_id,
        to_id,
        global_radio,
        command_history_radio,
    ) {
        tracing::error!("Failed to create connection: {}", e);
    }
}

fn dispatch_join_connection(
    from_id: String,
    to_id: String,
    unmatched: bool,
    global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: &mut Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    debug_assert_ne!(from_id.len(), 0);
    debug_assert_ne!(to_id.len(), 0);

    if let Err(error) = crate::services::command_integration::create_join_connection_with_command(
        from_id,
        to_id,
        unmatched,
        global_radio,
        command_history_radio,
    ) {
        tracing::error!("Failed to create join connection: {}", error);
    }
}

fn dispatch_unmatched_connection(
    from_id: String,
    to_id: String,
    global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: &mut Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    debug_assert_ne!(from_id.len(), 0);
    debug_assert_ne!(to_id.len(), 0);
    debug_assert!(from_id.len() <= from_id.capacity());
    debug_assert!(to_id.len() <= to_id.capacity());

    if let Err(e) = crate::services::command_integration::create_unmatched_connection_with_command(
        from_id,
        to_id,
        global_radio,
        command_history_radio,
    ) {
        tracing::error!("Failed to create unmatched connection: {}", e);
    }
}
