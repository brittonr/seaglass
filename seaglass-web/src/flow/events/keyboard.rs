//! Keyboard event handling for the flow canvas.
//!
//! Imperative shell: reads Dioxus state, computes keyboard actions, and dispatches commands.

use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_display_model::flow_logic;
use seaglass_types::pipeline::Pipeline;
use seaglass_types::pipeline::dag::has_cycle;
use seaglass_kernel::editor::PortRole;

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
                state.connecting_from_role = None;
                state.connecting_from_unmatched = false;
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

fn cycle_connect_candidate(
    nodes: &[seaglass_types::pipeline::Node],
    pending_id: &str,
    role: PortRole,
    current: Option<&str>,
    reverse: bool,
) -> Option<String> {
    let pending = nodes.iter().find(|node| node.id == pending_id)?;
    if !super::port_available(pending, role) || nodes.is_empty() {
        return None;
    }
    let len = nodes.len();
    let start = current.and_then(|id| nodes.iter().position(|node| node.id == id));
    for offset in 0..len {
        let index = match start {
            Some(index) if reverse => (index + len - 1 - offset) % len,
            Some(index) => (index + 1 + offset) % len,
            None if reverse => len - 1 - offset,
            None => offset,
        };
        let candidate = &nodes[index];
        let (source_id, target_id, candidate_role) = if role.is_output() {
            (pending_id, candidate.id.as_str(), PortRole::PrimaryInput)
        } else {
            (candidate.id.as_str(), pending_id, PortRole::MatchedOutput)
        };
        if candidate.id != pending_id
            && super::port_available(candidate, candidate_role)
            && !has_cycle(nodes, source_id, target_id)
        {
            return Some(candidate.id.to_string());
        }
    }
    None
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

    if let Some((from_node_index, is_output)) = state.connecting_from {
        let pipeline = global_radio.read();
        let source_id = pipeline.pipeline.get(from_node_index.index()).map(|node| node.id.as_str());
        let role = state.connecting_from_role.unwrap_or(if is_output {
            PortRole::MatchedOutput
        } else {
            PortRole::PrimaryInput
        });
        let next = source_id.and_then(|source_id| {
            cycle_connect_candidate(
                &pipeline.pipeline, source_id, role,
                state.keyboard_connect_candidate.as_deref(), is_shift,
            )
        });
        drop(pipeline);
        visual_state.write().keyboard_connect_candidate = next;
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
    if !super::port_available(&pipeline.pipeline[idx], PortRole::MatchedOutput) {
        return;
    }

    let candidate = cycle_connect_candidate(
        &pipeline.pipeline, selected_id, PortRole::MatchedOutput, None, false,
    );
    drop(pipeline);

    let mut state = visual_state.write();
    state.connecting_from = Some((crate::flow::types::GraphNodeIndex::new(idx), true));
    state.connecting_from_role = Some(PortRole::MatchedOutput);
    state.connecting_from_unmatched = false;
    state.keyboard_connect_candidate = candidate;
}

fn complete_connection(
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    mut global_radio: Radio<Pipeline, crate::models::DataChannel>,
    mut command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) {
    let state = visual_state();
    debug_assert!(state.zoom.is_finite());
    let Some((from_idx, is_output)) = state.connecting_from else {
        return;
    };
    let role = state.connecting_from_role.unwrap_or(if is_output {
        PortRole::MatchedOutput
    } else {
        PortRole::PrimaryInput
    });
    let Some(target_id) = state.keyboard_connect_candidate.clone() else {
        return;
    };
    let pipeline = global_radio.read();
    let from_id = pipeline.pipeline.get(from_idx.index()).map(|node| node.id.to_string());
    let valid = from_id.as_deref().is_some_and(|pending_id| {
        let source_id = if role.is_output() { pending_id } else { target_id.as_str() };
        let target_node_id = if role.is_output() { target_id.as_str() } else { pending_id };
        pipeline.pipeline.iter().any(|node| {
            node.id == source_id
                && super::port_available(node, if role.is_output() { role } else { PortRole::MatchedOutput })
        }) && pipeline.pipeline.iter().any(|node| {
            node.id == target_node_id
                && super::port_available(node, if role.is_input() { role } else { PortRole::PrimaryInput })
        }) && !has_cycle(&pipeline.pipeline, source_id, target_node_id)
    });
    drop(pipeline);

    {
        let mut state = visual_state.write();
        state.connecting_from = None;
        state.connecting_from_role = None;
        state.connecting_from_unmatched = false;
        state.keyboard_connect_candidate = None;
    }
    let Some(from_id) = from_id.filter(|_| valid) else {
        return;
    };
    let (source_id, target_node_id) = if role.is_output() {
        (from_id, target_id)
    } else {
        (target_id, from_id)
    };
    let result = match role {
        PortRole::JoinInput => crate::services::command_integration::create_join_connection_with_command(
            source_id, target_node_id, false, &mut global_radio, &mut command_history_radio,
        ),
        PortRole::UnmatchedOutput => crate::services::command_integration::create_unmatched_connection_with_command(
            source_id, target_node_id, &mut global_radio, &mut command_history_radio,
        ),
        PortRole::PrimaryInput | PortRole::MatchedOutput => crate::services::command_integration::create_connection_with_command(
            source_id, target_node_id, &mut global_radio, &mut command_history_radio,
        ),
    };
    if let Err(error) = result {
        tracing::error!("Failed to create connection: {}", error);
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
    let Ok(node_id) = seaglass_kernel::pipeline::NodeId::try_from(node_id) else {
        tracing::error!("Generated node ID is empty");
        return;
    };
    let node = seaglass_viewmodel::display::state_construction::build_new_node(
        seaglass_viewmodel::display::state_construction::NewNodeInput {
            node_id,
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

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_kernel::pipeline::NodeRoleKind;
    use seaglass_types::pipeline::Transformation;

    #[test]
    fn keyboard_cycle_skips_sink_as_output_and_source_as_input() {
        let mut source = seaglass_types::pipeline::Node::new(("source").try_into().expect("valid fixture ID"), "source");
        source.role = Some(NodeRoleKind::Source);
        let mut sink = seaglass_types::pipeline::Node::new(("sink").try_into().expect("valid fixture ID"), "sink");
        sink.role = Some(NodeRoleKind::Sink);
        let mut placeholder = seaglass_types::pipeline::Node::new(("placeholder").try_into().expect("valid fixture ID"), "placeholder");
        placeholder.transformations.push(Transformation::new("Join", "", ""));
        let nodes = vec![source, sink, placeholder];

        assert_eq!(
            cycle_connect_candidate(&nodes, "source", PortRole::MatchedOutput, None, false),
            Some("sink".to_string())
        );
        assert_eq!(
            cycle_connect_candidate(&nodes, "sink", PortRole::MatchedOutput, None, false),
            None
        );
        assert_eq!(
            cycle_connect_candidate(&nodes, "placeholder", PortRole::JoinInput, None, false),
            Some("source".to_string())
        );
    }
}
