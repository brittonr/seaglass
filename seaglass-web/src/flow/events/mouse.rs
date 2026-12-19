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

    if let Some((source_index, is_output)) = connecting_from {
        let role = state.connecting_from_role.unwrap_or(if is_output {
            seaglass_kernel::editor::PortRole::MatchedOutput
        } else {
            seaglass_kernel::editor::PortRole::PrimaryInput
        });
        state.snapped_position = nearest_visible_port(
            world_pos,
            source_index.index(),
            role,
            &pipeline_state.pipeline,
        );
    } else {
        state.snapped_position = None;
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

fn nearest_visible_port(
    position: crate::flow::types::UiPoint,
    source_index: usize,
    pending_role: seaglass_kernel::editor::PortRole,
    nodes: &[Node],
) -> Option<crate::flow::types::UiPoint> {
    use seaglass_kernel::editor::PortRole;

    let snap_distance = crate::flow::types::constants::MAGNETIC_SNAP_DISTANCE;
    let mut closest_squared = snap_distance * snap_distance;
    let mut result = None;
    let roles = if pending_role.is_output() {
        [PortRole::PrimaryInput, PortRole::JoinInput]
    } else {
        [PortRole::MatchedOutput, PortRole::UnmatchedOutput]
    };
    for (index, node) in nodes.iter().enumerate() {
        if index == source_index {
            continue;
        }
        for role in roles {
            if !super::port_available(node, role) {
                continue;
            }
            let port = crate::flow::rendering::port_world_position(node, role);
            let dx = position.x - port.x;
            let dy = position.y - port.y;
            let distance_squared = dx * dx + dy * dy;
            if distance_squared < closest_squared {
                closest_squared = distance_squared;
                result = Some(port);
            }
        }
    }
    result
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

fn drag_target(currently_dragging: Option<usize>, nodes: &[Node]) -> Option<DragTarget> {
    let dragged_idx = currently_dragging?;
    if let Some(node_id) = nodes.get(dragged_idx).map(|node| node.id.to_string()) {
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
    debug_assert_ne!(node_id.len(), 0);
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

#[cfg(test)]
mod snap_tests {
    use super::*;
    use crate::flow::types::UiPoint;
    use seaglass_kernel::{
        editor::{PortRole, Position},
        pipeline::NodeRoleKind,
    };
    use seaglass_types::pipeline::Transformation;

    fn at(id: &str, x: f32) -> Node {
        let mut node = Node::new((id).try_into().expect("valid fixture ID"), id);
        node.position = Some(Position::new(x, 0.0));
        node
    }

    #[test]
    fn snaps_to_nearest_join_input_and_preserves_primary_input() {
        let source = at("source", 0.0);
        let mut farther = at("farther", 100.0);
        farther
            .transformations
            .push(Transformation::new("Join", "", ""));
        let mut nearer = at("nearer", 112.0);
        nearer
            .transformations
            .push(Transformation::new("Join", "", ""));
        let nodes = [source, farther, nearer];
        let primary = nodes[2].input_port_position();
        let join = UiPoint::new(primary.x, primary.y + 12.0);

        assert_eq!(
            nearest_visible_port(join, 0, PortRole::MatchedOutput, &nodes),
            Some(join)
        );
        assert_eq!(
            nearest_visible_port(
                UiPoint::new(primary.x, primary.y - 2.0),
                0,
                PortRole::UnmatchedOutput,
                &nodes
            ),
            Some(UiPoint::new(primary.x, primary.y))
        );
        // The source's own input port must never become a target.
        let own_input = nodes[0].input_port_position();
        assert_eq!(
            nearest_visible_port(
                UiPoint::new(own_input.x, own_input.y),
                0,
                PortRole::MatchedOutput,
                &nodes
            ),
            None
        );
    }

    #[test]
    fn snaps_to_unmatched_output_and_preserves_matched_output() {
        let target = at("target", 0.0);
        let mut split = at("split", 100.0);
        split
            .transformations
            .push(Transformation::new("ConditionalSplit", "", ""));
        let nodes = [target, split];
        let matched = nodes[1].output_port_position();
        let unmatched = UiPoint::new(matched.x, matched.y + 12.0);

        assert_eq!(
            nearest_visible_port(unmatched, 0, PortRole::JoinInput, &nodes),
            Some(unmatched)
        );
        assert_eq!(
            nearest_visible_port(
                UiPoint::new(matched.x, matched.y - 2.0),
                0,
                PortRole::PrimaryInput,
                &nodes
            ),
            Some(UiPoint::new(matched.x, matched.y))
        );
    }

    #[test]
    fn unavailable_secondary_ports_do_not_snap() {
        let source = at("source", 0.0);
        let mut disabled_join = at("disabled-join", 100.0);
        let mut join = Transformation::new("Join", "", "");
        join.enabled = false;
        disabled_join.transformations.push(join);
        let primary = disabled_join.input_port_position();
        let near_join = UiPoint::new(primary.x, primary.y + 31.0);
        assert_eq!(
            nearest_visible_port(
                near_join,
                0,
                PortRole::MatchedOutput,
                &[source, disabled_join]
            ),
            None
        );

        let target = at("target", 0.0);
        let mut disabled_split = at("disabled-split", 100.0);
        let mut split = Transformation::new("ConditionalSplit", "", "");
        split.enabled = false;
        disabled_split.transformations.push(split);
        let matched = disabled_split.output_port_position();
        let near_unmatched = UiPoint::new(matched.x, matched.y + 31.0);
        assert_eq!(
            nearest_visible_port(
                near_unmatched,
                0,
                PortRole::PrimaryInput,
                &[target, disabled_split]
            ),
            None
        );

        let mut sink = at("sink", 100.0);
        sink.role = Some(NodeRoleKind::Sink);
        let sink_output = sink.output_port_position();
        assert_eq!(
            nearest_visible_port(
                UiPoint::new(sink_output.x, sink_output.y),
                0,
                PortRole::PrimaryInput,
                &[at("target", 0.0), sink]
            ),
            None
        );

        let mut hidden_join = at("hidden-join", 100.0);
        hidden_join.role = Some(NodeRoleKind::Source);
        hidden_join
            .transformations
            .push(Transformation::new("Join", "", ""));
        let input = hidden_join.input_port_position();
        assert_eq!(
            nearest_visible_port(
                UiPoint::new(input.x, input.y + 12.0),
                0,
                PortRole::MatchedOutput,
                &[at("source", 0.0), hidden_join]
            ),
            None
        );
    }
}
