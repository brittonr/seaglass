//! Event handling functions for the flow view
//!
//! Imperative shell: event handlers that read/write state and execute commands.
//! Pure computation helpers are extracted as functional core functions within.

use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;
use seaglass_ui_model::flow::event_model::{determine_click_action, FlowClickAction};

mod keyboard;
mod mouse;
mod ports;
mod viewport;
pub(super) fn port_available(
    node: &seaglass_types::pipeline::Node,
    role: seaglass_kernel::editor::PortRole,
) -> bool {
    let Ok(facts) = seaglass_kernel::editor::node_port_role_facts(&node.durable_spec()) else {
        return false;
    };
    facts.allows(role)
}

// =============================================================================
// Imperative Shell — Event handlers that read/write state
// =============================================================================

/// Extract mouse position from the event as page-level coordinates.
///
/// Uses `page_coordinates()` instead of `element_coordinates()` so that the
/// result is always relative to the page origin regardless of which child
/// element was the actual event target.  The caller must subtract the canvas
/// container offset (stored in `VisualGraphState`) before converting to world
/// coordinates.
pub fn extract_mouse_position(evt: &Event<MouseData>) -> crate::flow::types::UiPoint {
    crate::flow::types::UiPoint::new(
        evt.page_coordinates().x as f32,
        evt.page_coordinates().y as f32,
    )
}

/// Convert a page-level mouse position to canvas-local coordinates
/// by subtracting the cached canvas container offset.
pub fn page_to_canvas(
    page_pos: crate::flow::types::UiPoint,
    state: &crate::flow::state::VisualGraphState,
) -> crate::flow::types::UiPoint {
    crate::flow::types::UiPoint::new(
        page_pos.x - state.canvas_offset_x,
        page_pos.y - state.canvas_offset_y,
    )
}

/// Handle click event logic
pub fn handle_click_event(
    click_pos: crate::flow::types::UiPoint,
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    mut global_radio: Radio<Pipeline, crate::models::DataChannel>,
    mut command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    debug_assert!(click_pos.x.is_finite());
    debug_assert!(click_pos.y.is_finite());

    // Skip if context menu is open — the menu handles its own item clicks.
    // Mousedown already closed the menu, so this click is the "release" after
    // mousedown consumed the close. Just bail out.
    if visual_state().context_menu.is_some() {
        return;
    }

    // The compatibility hit-test knows only port direction. Reject hidden
    // terminal endpoints before it can start a gesture or enqueue a command.
    let action = {
        let data = global_radio.read();
        let connecting_from = visual_state().connecting_from;
        let action = determine_click_action(click_pos, &data.pipeline, connecting_from);
        let valid = match &action {
            FlowClickAction::CreateConnection { from_id, to_id, .. } => {
                data.pipeline.iter().any(|node| node.id == *from_id
                    && port_available(node, seaglass_kernel::editor::PortRole::MatchedOutput))
                    && data.pipeline.iter().any(|node| node.id == *to_id
                        && port_available(node, seaglass_kernel::editor::PortRole::PrimaryInput))
            }
            FlowClickAction::StartConnection { new_connecting_from: Some((index, is_output)) } => {
                data.pipeline.get(index.index()).is_some_and(|node| {
                    port_available(node, if *is_output {
                        seaglass_kernel::editor::PortRole::MatchedOutput
                    } else {
                        seaglass_kernel::editor::PortRole::PrimaryInput
                    })
                })
            }
            _ => true,
        };
        if !valid { return; }
        action
    };

    // Apply the determined action (imperative shell)
    match action {
        FlowClickAction::SelectNode(node_id) => {
            let result = crate::services::state::port::PipelineSelectionHandle::new(global_radio)
                .select_node_from(&node_id, seaglass_ui_model::NodeSelectionOrigin::Mouse);
            if !matches!(
                result,
                crate::services::state::port::PipelineStateOperationResult::Applied
            ) {
                tracing::debug!("Canvas selection was ignored: {result:?}");
            }
        }
        FlowClickAction::CreateConnection {
            new_connecting_from,
            from_id,
            to_id,
        } => {
            let mut state = visual_state.write();
            state.connecting_from = new_connecting_from;
            state.connecting_from_role = None;
            state.connecting_from_unmatched = false;
            drop(state);
            if let Err(e) = crate::services::command_integration::create_connection_with_command(
                from_id,
                to_id,
                &mut global_radio,
                &mut command_history_radio,
            ) {
                tracing::error!("Failed to create connection: {}", e);
            }
        }
        FlowClickAction::StartConnection {
            new_connecting_from,
        } => {
            let mut state = visual_state.write();
            state.connecting_from = new_connecting_from;
            state.connecting_from_role = new_connecting_from.map(|(_, is_output)| if is_output {
                seaglass_kernel::editor::PortRole::MatchedOutput
            } else {
                seaglass_kernel::editor::PortRole::PrimaryInput
            });
            state.connecting_from_unmatched = false;
        }
        FlowClickAction::ClearConnection => {
            let mut state = visual_state.write();
            state.connecting_from = None;
            state.connecting_from_role = None;
            state.connecting_from_unmatched = false;
        }
    }
}

/// Handle mouse move event logic.
pub fn handle_mousemove_event(
    position: crate::flow::types::UiPoint,
    visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    mouse::handle_move_event(position, visual_state, global_radio, command_history_radio);
}

/// Handle wheel event for zooming.
pub fn handle_wheel_event(
    evt: Event<WheelData>,
    visual_state: Signal<crate::flow::state::VisualGraphState>,
) {
    viewport::handle_wheel_event(evt, visual_state);
}

/// Handle mouse down event (start dragging or panning).
pub fn handle_mousedown_event(
    evt: Event<MouseData>,
    mouse_pos: crate::flow::types::UiPoint,
    world_pos: crate::flow::types::UiPoint,
    visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: Radio<Pipeline, crate::models::DataChannel>,
) {
    mouse::handle_down_event(evt, mouse_pos, world_pos, visual_state, global_radio);
}

// =============================================================================
// Port click handling — replaces coordinate-based hit-testing for ports
// =============================================================================

/// Handle a direct click on a port element.
pub fn handle_port_click_event(
    endpoint: seaglass_ui_model::flow::types::FlowEndpoint,
    visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    ports::handle_click_event(endpoint, visual_state, global_radio, command_history_radio);
}

/// Handle keyboard events on the flow canvas.
pub fn handle_canvas_keydown(
    evt: &Event<KeyboardData>,
    visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    keyboard::handle_canvas_keydown(evt, visual_state, global_radio, command_history_radio);
}

/// Handle context menu (right-click) event — open context menu at click position.
pub fn handle_contextmenu_event(
    evt: Event<MouseData>,
    canvas_pos: crate::flow::types::UiPoint,
    world_pos: crate::flow::types::UiPoint,
    visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: Radio<Pipeline, crate::models::DataChannel>,
) {
    viewport::handle_contextmenu_event(evt, canvas_pos, world_pos, visual_state, global_radio);
}

#[cfg(test)]
mod role_gate_tests {
    use super::*;
    use seaglass_kernel::pipeline::InputSource;
    use seaglass_types::pipeline::{Node, Transformation};
    use seaglass_kernel::editor::PortRole;

    #[test]
    fn source_with_transformations_cannot_start_an_invalid_connection() {
        let mut source = Node::new(("source").try_into().expect("valid fixture ID"), "source");
        source.role = Some(seaglass_kernel::pipeline::NodeRoleKind::Source);
        assert!(port_available(&source, PortRole::MatchedOutput));

        source.transformations.push(Transformation::new("ConditionalSplit", "", ""));
        assert!(!port_available(&source, PortRole::MatchedOutput));
        assert!(!port_available(&source, PortRole::UnmatchedOutput));
    }

    #[test]
    fn inferred_export_sink_has_inputs_but_no_output_ports() {
        let mut sink = Node::new(("export").try_into().expect("valid fixture ID"), "export");
        sink.input_source = InputSource::Node("upstream".try_into().expect("valid fixture ID"));
        sink.transformations.push(Transformation::new("Export", "", ""));
        assert_eq!(
            seaglass_types::pipeline::node_role_facts(&sink, None).unwrap().output_policy,
            seaglass_types::pipeline::NodeRoleOutputPolicy::ConsumesRows,
        );
        assert!(port_available(&sink, PortRole::PrimaryInput));
        assert!(!port_available(&sink, PortRole::MatchedOutput));

        sink.transformations.push(Transformation::new("ConditionalSplit", "", ""));
        assert!(!port_available(&sink, PortRole::UnmatchedOutput));

        sink.role = Some(seaglass_kernel::pipeline::NodeRoleKind::Sink);
        assert!(port_available(&sink, PortRole::PrimaryInput));
        assert!(!port_available(&sink, PortRole::MatchedOutput));
        assert!(!port_available(&sink, PortRole::UnmatchedOutput));
        sink.transformations[0].enabled = false;
        assert!(!port_available(&sink, PortRole::PrimaryInput));
        sink.role = None;
        assert!(port_available(&sink, PortRole::MatchedOutput));
        assert!(port_available(&sink, PortRole::UnmatchedOutput));
    }

    #[test]
    fn inferred_file_and_original_sources_do_not_expose_input_ports() {
        use seaglass_kernel::pipeline::NodeRoleKind;

        for input_source in [InputSource::File, InputSource::Original] {
            let mut source = Node::new(("source").try_into().expect("valid fixture ID"), "source");
            source.input_source = input_source;
            assert_eq!(
                seaglass_types::pipeline::node_role_facts(&source, None).unwrap().role,
                NodeRoleKind::Source,
            );
            assert!(!port_available(&source, PortRole::PrimaryInput));
            assert!(port_available(&source, PortRole::MatchedOutput));

            let mut transformation = Transformation::new("UpperCase", "column", "");
            transformation.enabled = false;
            source.transformations.push(transformation);
            assert_eq!(
                seaglass_types::pipeline::node_role_facts(&source, None).unwrap().role,
                NodeRoleKind::Transform,
            );
            assert!(port_available(&source, PortRole::PrimaryInput));

            source.transformations.clear();
            source.input_source = InputSource::Node("upstream".try_into().expect("valid fixture ID"));
            assert!(port_available(&source, PortRole::PrimaryInput));
        }
    }
}
