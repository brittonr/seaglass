//! Mouse movement and button handling for the flow canvas.
//!
//! Imperative shell: updates canvas state and dispatches drag commands.

use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_display_model::flow_logic;
use seaglass_types::pipeline::{Node, Pipeline};

enum DragTarget {
    NodeId(String),
    FallbackIndex(u64),
}

/// Handle mouse move event logic.
// FCIS: Intentionally imperative — lock ordering across pipeline/canvas state makes pure extraction risky.
pub(super) fn handle_move_event(
    position: crate::flow::types::UiPoint,
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    mut global_radio: Radio<Pipeline, crate::models::DataChannel>,
    mut command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    debug_assert!(position.x.is_finite());
    debug_assert!(position.y.is_finite());

    let mut state = visual_state.write();
    if update_pan(&mut state, position) {
        return;
    }

    let world_pos = crate::flow::state::screen_to_world(position, &state);
    state.mouse_position = world_pos;

    let connecting_from = state.connecting_from;
    let currently_dragging = state.currently_dragging;
    let pipeline_state = global_radio.read();

    if connecting_from.is_some() {
        state.snapped_position = crate::flow::interactions::find_nearest_port(
            world_pos,
            connecting_from,
            &pipeline_state.pipeline,
        );
    }

    let drag_target = drag_target(currently_dragging, &pipeline_state.pipeline);
    drop(pipeline_state);
    drop(state);

    execute_drag_target(
        drag_target,
        world_pos,
        &mut global_radio,
        &mut command_history_radio,
    );
}

/// Handle mouse down event logic.
pub(super) fn handle_down_event(
    evt: Event<MouseData>,
    mouse_pos: crate::flow::types::UiPoint,
    world_pos: crate::flow::types::UiPoint,
    visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: Radio<Pipeline, crate::models::DataChannel>,
) {
    debug_assert!(mouse_pos.x.is_finite());
    debug_assert!(mouse_pos.y.is_finite());
    debug_assert!(world_pos.x.is_finite());
    debug_assert!(world_pos.y.is_finite());

    if is_auxiliary_button(&evt) {
        start_pan(visual_state, mouse_pos);
        return;
    }

    if is_primary_button(&evt) {
        handle_primary_down(world_pos, visual_state, global_radio);
    }
}

fn update_pan(
    state: &mut crate::flow::state::VisualGraphState,
    position: crate::flow::types::UiPoint,
) -> bool {
    debug_assert!(position.x.is_finite());
    debug_assert!(position.y.is_finite());

    if !state.is_panning {
        return false;
    }

    let (new_pan_x, new_pan_y) = compute_pan_offsets(position, state);
    state.pan_x = new_pan_x;
    state.pan_y = new_pan_y;
    state.last_pan_position = position;
    true
}

fn compute_pan_offsets(
    current_position: crate::flow::types::UiPoint,
    state: &crate::flow::state::VisualGraphState,
) -> (f32, f32) {
    debug_assert!(current_position.x.is_finite());
    debug_assert!(current_position.y.is_finite());

    flow_logic::compute_pan_offsets(flow_logic::PanInput {
        current_x: current_position.x,
        current_y: current_position.y,
        last_x: state.last_pan_position.x,
        last_y: state.last_pan_position.y,
        current_pan_x: state.pan_x,
        current_pan_y: state.pan_y,
    })
}

fn drag_target(
    currently_dragging: Option<usize>,
    nodes: &[Node],
) -> Option<DragTarget> {
    debug_assert!(nodes.iter().all(|node| !node.id.is_empty()));

    let dragged_idx = currently_dragging?;
    if let Some(node_id) = nodes.get(dragged_idx).map(|node| node.id.clone()) {
        return Some(DragTarget::NodeId(node_id));
    }

    dragged_node_index(dragged_idx).map(DragTarget::FallbackIndex)
}

fn dragged_node_index(index: usize) -> Option<u64> {
    match u64::try_from(index) {
        Ok(index) => Some(index),
        Err(_) => {
            tracing::error!("Dragged node index {} does not fit in u64", index);
            None
        }
    }
}

fn execute_drag_target(
    drag_target: Option<DragTarget>,
    world_pos: crate::flow::types::UiPoint,
    global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: &mut Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    debug_assert!(world_pos.x.is_finite());
    debug_assert!(world_pos.y.is_finite());

    match drag_target {
        Some(DragTarget::NodeId(node_id)) => {
            execute_node_drag(node_id, world_pos, global_radio, command_history_radio);
        }
        Some(DragTarget::FallbackIndex(dragged_idx)) => {
            execute_fallback_drag(dragged_idx, world_pos, global_radio, command_history_radio);
        }
        None => {}
    }
}

fn execute_node_drag(
    node_id: String,
    world_pos: crate::flow::types::UiPoint,
    global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: &mut Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    debug_assert!(!node_id.is_empty());
    debug_assert!(world_pos.x.is_finite());

    let new_pos_f64 = (world_pos.x as f64, world_pos.y as f64);
    let command = Box::new(crate::commands::MoveNodeCommand::new_at(
        &node_id,
        new_pos_f64,
        crate::time::merge_instant(),
        crate::time::command_timestamp(),
    ));
    if let Err(e) = crate::commands::execute_command(command, global_radio, command_history_radio) {
        tracing::error!("Failed to move node via command: {}", e);
    }
}

fn execute_fallback_drag(
    dragged_idx: u64,
    world_pos: crate::flow::types::UiPoint,
    global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: &mut Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    debug_assert!(world_pos.x.is_finite());
    debug_assert!(world_pos.y.is_finite());

    let command = Box::new(crate::commands::UpdateNodePositionFallbackCommand::new_at(
        dragged_idx,
        crate::flow::types::ui_point_to_position(world_pos),
        crate::time::command_timestamp(),
    ));
    if let Err(e) = crate::commands::execute_command(command, global_radio, command_history_radio) {
        tracing::error!("Failed to move node via fallback command: {}", e);
    }
}

fn is_auxiliary_button(evt: &Event<MouseData>) -> bool {
    evt.held_buttons()
        .contains(dioxus::html::input_data::MouseButton::Auxiliary)
}

fn is_primary_button(evt: &Event<MouseData>) -> bool {
    evt.held_buttons()
        .contains(dioxus::html::input_data::MouseButton::Primary)
}

fn start_pan(
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    mouse_pos: crate::flow::types::UiPoint,
) {
    debug_assert!(mouse_pos.x.is_finite());
    debug_assert!(mouse_pos.y.is_finite());

    let mut state = visual_state.write();
    state.is_panning = true;
    state.last_pan_position = mouse_pos;
}

fn handle_primary_down(
    world_pos: crate::flow::types::UiPoint,
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: Radio<Pipeline, crate::models::DataChannel>,
) {
    debug_assert!(world_pos.x.is_finite());
    debug_assert!(world_pos.y.is_finite());

    if visual_state().context_menu.is_some() {
        visual_state.write().context_menu = None;
        return;
    }

    let pipeline_state = global_radio.read();
    if let Some(node_index) =
        crate::flow::interactions::find_clicked_node(world_pos, &pipeline_state.pipeline)
    {
        tracing::trace!("Started dragging node at index {}", node_index.index());
        visual_state.write().currently_dragging = Some(node_index.index());
    }
}
