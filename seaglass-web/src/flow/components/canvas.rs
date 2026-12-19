//! Two-layer flow canvas shell.

use dioxus::prelude::*;
use dioxus_radio::prelude::*;

mod actions;
mod model;

/// Two-layer flow canvas component.
#[component]
pub fn FlowCanvas(
    pipeline: ReadSignal<Vec<seaglass_types::pipeline::Node>>,
    selected_node_id: Option<String>,
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    mut global_radio: Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>,
    command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) -> Element {
    if let Some(node_id) = selected_node_id.as_ref() {
        debug_assert!(!node_id.is_empty());
        debug_assert!(node_id.len() <= node_id.capacity());
    }

    let click_seen = use_signal(|| false);
    let onclick = {
        let visual_state = visual_state;
        let global_radio = global_radio;
        let command_history_radio = command_history_radio;
        let mut click_seen = click_seen;
        move |evt: Event<MouseData>| {
            if click_seen() {
                click_seen.set(false);
                return;
            }
            let page_pos = crate::flow::events::extract_mouse_position(&evt);
            let state = visual_state();
            let canvas_pos = crate::flow::events::page_to_canvas(page_pos, &state);
            let world_pos = crate::flow::state::screen_to_world(canvas_pos, &state);
            drop(state);
            crate::flow::events::handle_click_event(
                world_pos,
                visual_state,
                global_radio,
                command_history_radio,
            );
        }
    };

    let onmousemove = {
        let visual_state = visual_state;
        let global_radio = global_radio;
        let command_history_radio = command_history_radio;
        move |evt: Event<MouseData>| {
            let page_pos = crate::flow::events::extract_mouse_position(&evt);
            let state = visual_state();
            let canvas_pos = crate::flow::events::page_to_canvas(page_pos, &state);
            drop(state);
            crate::flow::events::handle_mousemove_event(
                canvas_pos,
                visual_state,
                global_radio,
                command_history_radio,
            );
        }
    };

    let onmousedown = {
        let visual_state = visual_state;
        let global_radio = global_radio;
        move |evt: Event<MouseData>| {
            let page_pos = crate::flow::events::extract_mouse_position(&evt);
            let state = visual_state();
            let canvas_pos = crate::flow::events::page_to_canvas(page_pos, &state);
            let world_pos = crate::flow::state::screen_to_world(canvas_pos, &state);
            drop(state);
            crate::flow::events::handle_mousedown_event(
                evt,
                canvas_pos,
                world_pos,
                visual_state,
                global_radio,
            );
        }
    };

    let onmouseup = {
        let mut visual_state = visual_state;
        move |_| {
            let mut state = visual_state.write();
            state.currently_dragging = None;
            state.is_panning = false;
        }
    };

    let onwheel = {
        let visual_state = visual_state;
        move |evt: Event<WheelData>| {
            crate::flow::events::handle_wheel_event(evt, visual_state);
        }
    };

    let onkeydown = {
        let visual_state = visual_state;
        let global_radio = global_radio;
        let command_history_radio = command_history_radio;
        move |evt: Event<KeyboardData>| {
            crate::flow::events::handle_canvas_keydown(
                &evt,
                visual_state,
                global_radio,
                command_history_radio,
            );
        }
    };

    let oncontextmenu = {
        let visual_state = visual_state;
        let global_radio = global_radio;
        move |evt: Event<MouseData>| {
            let page_pos = crate::flow::events::extract_mouse_position(&evt);
            let state = visual_state();
            let canvas_pos = crate::flow::events::page_to_canvas(page_pos, &state);
            let world_pos = crate::flow::state::screen_to_world(canvas_pos, &state);
            drop(state);
            crate::flow::events::handle_contextmenu_event(
                evt,
                canvas_pos,
                world_pos,
                visual_state,
                global_radio,
            );
        }
    };

    let onmounted = {
        let mut visual_state = visual_state;
        move |evt: Event<MountedData>| async move {
            if let Ok(rect) = evt.data().get_client_rect().await {
                let mut state = visual_state.write();
                state.canvas_offset_x = rect.origin.x as f32;
                state.canvas_offset_y = rect.origin.y as f32;
                state.canvas_width = rect.size.width as f32;
                state.canvas_height = rect.size.height as f32;
            }
        }
    };

    let state = visual_state();
    let nodes_snapshot = pipeline();
    let node_views = model::node_views(&nodes_snapshot);
    let svg_transform = format!(
        "translate({}, {}) scale({})",
        state.pan_x, state.pan_y, state.zoom
    );
    let has_nodes = !nodes_snapshot.is_empty();
    let first_use_context = {
        let pipeline = global_radio.read();
        crate::components::first_use::first_use_context_from_pipeline(&pipeline)
    };
    let empty_canvas_guidance = crate::components::first_use::first_use_surface_guidance(
        crate::components::first_use::FirstUseSurfaceKind::FlowCanvas,
        &first_use_context,
    );
    let is_connecting = state.connecting_from.is_some();
    let container_class = if is_connecting {
        "pipeline-canvas-container connecting"
    } else {
        "pipeline-canvas-container"
    };
    let background_state = state.clone();
    let context_menu_data = model::context_menu(&state, &node_views);

    rsx! {
        div {
            class: "flow-canvas-root",

            onmouseup: {
                let mut visual_state = visual_state;
                let mut global_radio = global_radio;
                let mut command_history_radio = command_history_radio;
                move |_| {
                    let action = visual_state.write().pending_menu_action.take();
                    if let Some(action) = action {
                        actions::execute_pending_menu_action(
                            action,
                            &mut global_radio,
                            &mut command_history_radio,
                        );
                    }
                }
            },

            div {
                class: "{container_class}",
                "data-testid": "flow-canvas",
                tabindex: 0,
                onmounted: onmounted,
                onkeydown: onkeydown,
                onmousedown: onmousedown,
                onmousemove: onmousemove,
                onmouseup: onmouseup,
                onclick: onclick,
                onwheel: onwheel,
                oncontextmenu: oncontextmenu,

                svg {
                    class: "pipeline-canvas-svg",

                    {crate::flow::rendering::render_edge_markers()}

                    crate::flow::components::background::BackgroundPattern {
                        visual_state: background_state,
                    }

                    g {
                        transform: "{svg_transform}",

                        {crate::flow::rendering::render_connection_lines(&nodes_snapshot, state.zoom)}
                        {crate::flow::rendering::render_preview_line(&nodes_snapshot, &visual_state())}
                    }
                }

                div {
                    class: "pipeline-canvas-nodes",

                    if !has_nodes {
                        div {
                            class: "pipeline-canvas-empty",
                            "data-testid": empty_canvas_guidance.test_id,
                            onclick: move |event: Event<MouseData>| event.stop_propagation(),
                            span {
                                class: "pipeline-canvas-empty-heading",
                                "{empty_canvas_guidance.title}"
                            }

                            span {
                                class: "pipeline-canvas-empty-hint",
                                "{empty_canvas_guidance.summary}"
                            }

                            span {
                                class: "pipeline-canvas-empty-hint",
                                "Primary action: {empty_canvas_guidance.primary_action_label}"
                            }

                            span {
                                class: "pipeline-canvas-empty-hint",
                                "Next: {empty_canvas_guidance.next_action}"
                            }

                            crate::components::first_use::GuidedFirstUsePanel {}
                        }
                    }

                    {nodes_snapshot.iter().zip(node_views.iter()).enumerate().map(|(idx, (node, node_view))| {
                        let card = model::node_card(model::NodeCardInput {
                            index: idx,
                            node: node_view,
                            selected_node_id: selected_node_id.as_deref(),
                            state: &state,
                            nodes: &node_views,
                        });

                        rsx! {
                            crate::flow::components::canvas_node::CanvasNode {
                                key: "{node.id}",
                                node_id: node.id.to_string(),
                                name: node.name.clone(),
                                node_index: card.node_index,
                                source_type: card.source_type,
                                screen_x: card.screen_x,
                                screen_y: card.screen_y,
                                zoom: state.zoom,
                                is_selected: card.is_selected,
                                is_snap_target: card.is_snap_target,
                                is_connect_candidate: card.is_connect_candidate,
                                is_dirty: node.dirty,
                                execution_state: node.execution_state.clone(),
                                transform_count: node.transformation_count(),
                                validation_count: node.validation_count(),
                                is_connected: card.is_connected,
                                fanout_count: card.fanout_count,
                                has_primary_input: crate::flow::events::port_available(node, seaglass_kernel::editor::PortRole::PrimaryInput),
                                has_matched_output: crate::flow::events::port_available(node, seaglass_kernel::editor::PortRole::MatchedOutput),
                                has_join: crate::flow::events::port_available(node, seaglass_kernel::editor::PortRole::JoinInput),
                                has_split: crate::flow::events::port_available(node, seaglass_kernel::editor::PortRole::UnmatchedOutput),
                                row_count: card.row_count,
                                column_count: card.column_count,
                                on_connector_click: {
                                    let visual_state = visual_state;
                                    let global_radio = global_radio;
                                    let command_history_radio = command_history_radio;
                                    let mut click_seen = click_seen;
                                    move |endpoint: seaglass_ui_model::flow::types::FlowEndpoint| {
                                        click_seen.set(true);
                                        crate::flow::events::handle_port_click_event(
                                            endpoint,
                                            visual_state,
                                            global_radio,
                                            command_history_radio,
                                        );
                                    }
                                },
                            }
                        }
                    })}
                }

                crate::flow::components::controls::FlowControls {
                    visual_state: visual_state,
                    nodes: pipeline,
                    global_radio: global_radio,
                    command_history_radio: command_history_radio,
                }
            }

            if let Some(context_menu) = context_menu_data {
                crate::flow::components::context_menu::CanvasContextMenu {
                    menu_state: context_menu.menu_state,
                    has_input: context_menu.target_has_input,
                    canvas_width: state.canvas_width,
                    canvas_height: state.canvas_height,
                    visual_state: visual_state,
                }
            }
        }
    }
}
