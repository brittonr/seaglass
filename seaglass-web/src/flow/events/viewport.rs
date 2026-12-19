//! Viewport wheel and context-menu handling for the flow canvas.
//!
//! Imperative shell: updates zoom/pan/context-menu state from Dioxus events.

use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_display_model::flow_logic;
use seaglass_types::pipeline::{Node, Pipeline};

struct ZoomEventValues {
    delta_y: f32,
    mouse_x: f32,
    mouse_y: f32,
}

/// Handle wheel event for zooming.
pub(super) fn handle_wheel_event(
    evt: Event<WheelData>,
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
) {
    evt.prevent_default();

    if visual_state().context_menu.is_some() {
        visual_state.write().context_menu = None;
    }

    let event_values = ZoomEventValues {
        delta_y: evt.delta().strip_units().y as f32,
        mouse_x: evt.client_coordinates().x as f32,
        mouse_y: evt.client_coordinates().y as f32,
    };
    debug_assert!(event_values.delta_y.is_finite());
    debug_assert!(event_values.mouse_x.is_finite());
    debug_assert!(event_values.mouse_y.is_finite());

    let mut state = visual_state.write();
    let (new_zoom, new_pan_x, new_pan_y) = compute_zoom_transform(event_values, &state);

    state.zoom = new_zoom;
    state.pan_x = new_pan_x;
    state.pan_y = new_pan_y;
}

/// Handle context menu (right-click) event — open context menu at click position.
pub(super) fn handle_contextmenu_event(
    evt: Event<MouseData>,
    canvas_pos: crate::flow::types::UiPoint,
    world_pos: crate::flow::types::UiPoint,
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: Radio<Pipeline, crate::models::DataChannel>,
) {
    evt.prevent_default();
    debug_assert!(canvas_pos.x.is_finite());
    debug_assert!(canvas_pos.y.is_finite());
    debug_assert!(world_pos.x.is_finite());
    debug_assert!(world_pos.y.is_finite());

    let pipeline_state = global_radio.read();
    let target = context_target(world_pos, &pipeline_state.pipeline);

    visual_state.write().context_menu = Some(seaglass_ui_model::flow::state::ContextMenuState {
        screen_x: canvas_pos.x,
        screen_y: canvas_pos.y,
        world_pos,
        target,
    });
}

fn compute_zoom_transform(
    event_values: ZoomEventValues,
    state: &crate::flow::state::VisualGraphState,
) -> (f32, f32, f32) {
    debug_assert!(event_values.delta_y.is_finite());
    debug_assert!(event_values.mouse_x.is_finite());
    debug_assert!(event_values.mouse_y.is_finite());

    flow_logic::compute_zoom_transform(flow_logic::ZoomInput {
        delta_y: event_values.delta_y,
        mouse_x: event_values.mouse_x,
        mouse_y: event_values.mouse_y,
        current_zoom: state.zoom,
        current_pan_x: state.pan_x,
        current_pan_y: state.pan_y,
    })
}

fn context_target(
    world_pos: crate::flow::types::UiPoint,
    nodes: &[Node],
) -> seaglass_ui_model::flow::state::ContextMenuTarget {
    debug_assert!(world_pos.x.is_finite());
    debug_assert!(world_pos.y.is_finite());

    let Some(node_index) = crate::flow::interactions::find_clicked_node(world_pos, nodes) else {
        return seaglass_ui_model::flow::state::ContextMenuTarget::Canvas;
    };

    nodes
        .get(node_index.index())
        .map(|node| seaglass_ui_model::flow::state::ContextMenuTarget::Node(node.id.to_string()))
        .unwrap_or(seaglass_ui_model::flow::state::ContextMenuTarget::Canvas)
}
