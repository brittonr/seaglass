//! Keyboard event handling for the flow canvas.
//!
//! Imperative shell: reads Dioxus state, computes keyboard actions, and dispatches commands.

use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_display_model::flow_logic;
use seaglass_types::pipeline::Pipeline;

/// Handle keyboard events on the flow canvas.
///
/// Supports:
///   Tab / Shift+Tab — cycle node selection (or cycle target in connect mode)
///   c — start connecting from selected node's output
///   Enter — complete keyboard connection to candidate target
///   Escape — cancel connection or close context menu
pub(super) fn handle_canvas_keydown(
    evt: &Event<KeyboardData>,
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    let key = evt.key();
    {
        let state = visual_state();
        debug_assert!(state.zoom.is_finite());
        debug_assert!(state.canvas_height.is_finite());
    }

    match key {
        Key::Escape => {
            let mut state = visual_state.write();
            if state.context_menu.is_some() {
                state.context_menu = None;
                return;
            }
            if state.connecting_from.is_some() || state.keyboard_connect_candidate.is_some() {
                state.connecting_from = None;
                state.keyboard_connect_candidate = None;
            }
        }
        Key::Tab => cycle_canvas_tab_selection(evt, visual_state, global_radio),
        Key::Character(ref c) if c == "c" || c == "C" => {
            start_connection(visual_state, global_radio);
        }
        Key::Enter => {
            complete_connection(visual_state, global_radio, command_history_radio);
        }
        Key::Character(ref c) if c == "n" || c == "N" => {
            add_node(visual_state, global_radio, command_history_radio);
        }
        _ => {}
    }
}

fn cycle_canvas_tab_selection(
    evt: &Event<KeyboardData>,
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: Radio<Pipeline, crate::models::DataChannel>,
) {
    evt.prevent_default();
    let state = visual_state();
    let is_shift = evt.modifiers().shift();
    debug_assert!(state.zoom.is_finite());
    debug_assert!(state.canvas_width.is_finite());

    if let Some((from_node_index, _)) = state.connecting_from {
        let pipeline = global_radio.read();
        let from_idx = from_node_index.index();
        let source_id = pipeline.pipeline.get(from_idx).map(|node| node.id.as_str());
        let current = state.keyboard_connect_candidate.as_deref();

        if let Some(source_id) = source_id {
            let next = flow_logic::cycle_connect_candidate(
                &pipeline.pipeline,
                source_id,
                current,
                is_shift,
            );
            drop(pipeline);
            visual_state.write().keyboard_connect_candidate = next;
        }
        return;
    }

    let pipeline = global_radio.read();
    let selected = pipeline.selected_node_id.as_deref();
    let next = flow_logic::cycle_node_selection(&pipeline.pipeline, selected, is_shift);
    drop(pipeline);

    if let Some(next_id) = next {
        let result = crate::services::state::port::PipelineSelectionHandle::new(global_radio)
            .select_node_from(&next_id, seaglass_ui_model::NodeSelectionOrigin::Keyboard);
        if !matches!(
            result,
            crate::services::state::port::PipelineStateOperationResult::Applied
        ) {
            tracing::debug!("Keyboard selection was ignored: {result:?}");
        }
    }
}

fn start_connection(
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    global_radio: Radio<Pipeline, crate::models::DataChannel>,
) {
    {
        let state = visual_state();
        debug_assert!(state.zoom.is_finite());
        debug_assert!(state.canvas_width.is_finite());
    }

    let pipeline = global_radio.read();
    let Some(selected_id) = pipeline.selected_node_id.as_ref() else {
        return;
    };
    let Some(idx) = pipeline
        .pipeline
        .iter()
        .position(|node| node.id == *selected_id)
    else {
        return;
    };

    let candidate =
        flow_logic::cycle_connect_candidate(&pipeline.pipeline, selected_id, None, false);
    drop(pipeline);

    let mut state = visual_state.write();
    state.connecting_from = Some((crate::flow::types::GraphNodeIndex::new(idx), true));
    state.keyboard_connect_candidate = candidate;
}

fn complete_connection(
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    mut global_radio: Radio<Pipeline, crate::models::DataChannel>,
    mut command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    let state = visual_state();
    debug_assert!(state.zoom.is_finite());
    debug_assert!(state.pan_x.is_finite());
    let Some((from_idx, _)) = state.connecting_from else {
        return;
    };
    let Some(target_id) = state.keyboard_connect_candidate.clone() else {
        return;
    };

    let pipeline = global_radio.read();
    let from_id = pipeline
        .pipeline
        .get(from_idx.index())
        .map(|node| node.id.clone());
    drop(pipeline);

    {
        let mut state = visual_state.write();
        state.connecting_from = None;
        state.keyboard_connect_candidate = None;
    }

    let Some(from_id) = from_id else {
        return;
    };

    if let Err(e) = crate::services::command_integration::create_connection_with_command(
        from_id,
        target_id,
        &mut global_radio,
        &mut command_history_radio,
    ) {
        tracing::error!("Failed to create connection: {}", e);
    }
}

fn add_node(
    visual_state: Signal<crate::flow::state::VisualGraphState>,
    mut global_radio: Radio<Pipeline, crate::models::DataChannel>,
    mut command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    let state = visual_state();
    debug_assert!(state.zoom.is_finite());
    debug_assert!(state.zoom > 0.0);
    if state.connecting_from.is_some() || state.context_menu.is_some() {
        return;
    }

    let center_world_x = (state.canvas_width / 2.0 - state.pan_x) / state.zoom;
    let center_world_y = (state.canvas_height / 2.0 - state.pan_y) / state.zoom;
    let node_id = crate::ids::node_id();
    let node = seaglass_viewmodel::display::state_construction::build_new_node(
        seaglass_viewmodel::display::state_construction::NewNodeInput {
            node_id: &node_id,
            file_loaded: false,
            position: seaglass_viewmodel::display::state_construction::NewNodePosition {
                x: center_world_x,
                y: center_world_y,
            },
        },
    );
    let cmd = Box::new(crate::commands::AddNodeCommand::new_at(
        node,
        crate::time::command_timestamp(),
    ));
    if let Err(e) =
        crate::commands::execute_command(cmd, &mut global_radio, &mut command_history_radio)
    {
        tracing::error!("Failed to add node via N key: {}", e);
    }
}
