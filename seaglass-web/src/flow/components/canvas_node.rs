//! HTML card node component for the flow canvas
//!
//! Pure RSX rendering — no platform I/O.

use dioxus::prelude::*;
use seaglass_types::pipeline::execution_state::NodeExecutionState;
use seaglass_kernel::editor::PortRole;
use seaglass_ui_model::flow::types::FlowEndpoint;

const JOIN_PORT_SVG_DIMENSION: &str = "14";
const JOIN_PORT_SVG_VIEW_BOX: &str = "0 0 14 14";
const JOIN_PORT_CIRCLE_CENTER: &str = "7";
const JOIN_PORT_CIRCLE_RADIUS: &str = "6";
const JOIN_PORT_STROKE_WIDTH: &str = "1.5";

/// A single pipeline node rendered as an HTML card.
///
/// Positioned absolutely within the HTML node layer. The parent computes
/// screen-space `left`/`top` from world coordinates, zoom, and pan.
///
/// Ports are absolutely positioned at the left/right center to match
/// the geometry constants used by SVG connection lines and hit-testing.
#[component]
pub(crate) fn CanvasNode(
    node_id: String,
    name: String,
    node_index: u32,
    source_type: String,
    screen_x: f32,
    screen_y: f32,
    zoom: f32,
    is_selected: bool,
    is_snap_target: bool,
    is_connect_candidate: bool,
    is_dirty: bool,
    execution_state: NodeExecutionState,
    transform_count: u32,
    validation_count: u32,
    is_connected: bool,
    fanout_count: u64,
    has_primary_input: bool,
    has_matched_output: bool,
    has_join: bool,
    has_split: bool,
    row_count: Option<u64>,
    column_count: Option<u32>,
    on_connector_click: EventHandler<FlowEndpoint>,
) -> Element {
    let selected_class = if is_selected { "selected" } else { "" };
    let snap_class = if is_snap_target { "snap-target" } else { "" };
    let candidate_class = if is_connect_candidate {
        "connect-candidate"
    } else {
        ""
    };
    let connected_class = if is_connected { "port-connected" } else { "" };

    let (state_icon, state_class) = match &execution_state {
        NodeExecutionState::Idle => ("", ""),
        NodeExecutionState::Running => ("\u{27F3}", "state-running"),
        NodeExecutionState::Completed => ("\u{2713}", "state-completed"),
        NodeExecutionState::Cached => ("\u{2713}", "state-cached"),
        NodeExecutionState::Error(_) => ("\u{2717}", "state-error"),
    };

    let error_title = match &execution_state {
        NodeExecutionState::Error(msg) => msg.clone(),
        _ => String::new(),
    };

    let has_badges = transform_count > 0 || validation_count > 0;
    let has_metrics = row_count.is_some();

    // Clone node_id for each port's closure
    let input_nid = node_id.clone();
    let join_nid = node_id.clone();
    let output_nid = node_id.clone();
    let unmatched_nid = node_id.clone();

    rsx! {
        div {
            key: "node-{node_id}",
            class: "canvas-node {selected_class} {snap_class} {candidate_class}",
            "data-testid": "flow-node-{node_id}",
            style: "left: {screen_x}px; top: {screen_y}px; transform: scale({zoom}); transform-origin: 0 0;",

            // Header
            div {
                class: "canvas-node-header",

                span {
                    class: "canvas-node-index",
                    "#{node_index}"
                }

                span {
                    class: "canvas-node-sep",
                    "\u{00B7}"
                }

                span {
                    class: "canvas-node-label",
                    "{name}"
                }

                if !source_type.is_empty() {
                    span {
                        class: "canvas-node-source",
                        "{source_type}"
                    }
                }

                if is_dirty {
                    span {
                        class: "canvas-node-dirty",
                        title: "Unsaved changes",
                    }
                }

                if !state_icon.is_empty() {
                    span {
                        class: "canvas-node-status {state_class}",
                        title: "{error_title}",
                        "{state_icon}"
                    }
                }
            }

            // Metrics line (row × col count)
            if has_metrics {
                div {
                    class: "canvas-node-metrics",
                    {
                        let rows = row_count.unwrap_or(0);
                        let cols = column_count.unwrap_or(0);
                        format!("{rows} rows × {cols} cols")
                    }
                }
            }

            // Body with badges
            if has_badges {
                div {
                    class: "canvas-node-body",

                    if transform_count > 0 {
                        span {
                            class: "canvas-node-badge",
                            "{transform_count} TRANSFORMS"
                        }
                    }

                    if validation_count > 0 {
                        span {
                            class: "canvas-node-badge",
                            "{validation_count} RULES"
                        }
                    }
                }
            }

            // Ports — absolutely positioned at left/right center of node card.
            // Positions match the geometry constants (INPUT_PORT_OFFSET_X/Y,
            // OUTPUT_PORT_OFFSET_X/Y) so SVG lines connect at the right spot.
            div {
                class: "canvas-node-ports",

                // Source-only nodes have no primary input.
                if has_primary_input {
                div {
                    class: "port-marker port-input {connected_class}",
                    onmousedown: move |evt: Event<MouseData>| {
                        evt.stop_propagation();
                    },
                    onclick: move |evt: Event<MouseData>| {
                        evt.stop_propagation();
                        on_connector_click.call(FlowEndpoint::new(
                            input_nid.clone(),
                            PortRole::PrimaryInput,
                        ));
                    },

                    svg {
                        class: "port-circle-svg",
                        width: "14",
                        height: "14",
                        view_box: "0 0 14 14",

                        circle {
                            cx: "7",
                            cy: "7",
                            r: "6",
                            fill: "var(--color-bg-secondary)",
                            stroke: "var(--color-border-primary)",
                            stroke_width: "1.5",
                        }
                    }
                }
                }

                // Join input port — only for nodes with Join semantics
                if has_join {
                    div {
                        class: "port-marker port-input port-join",
                        "data-testid": "input-port-join",
                        title: "Join input",
                        onmousedown: move |evt: Event<MouseData>| {
                            evt.stop_propagation();
                        },
                        onclick: move |evt: Event<MouseData>| {
                            evt.stop_propagation();
                            on_connector_click.call(FlowEndpoint::new(
                                join_nid.clone(),
                                PortRole::JoinInput,
                            ));
                        },

                        svg {
                            class: "port-circle-svg",
                            width: JOIN_PORT_SVG_DIMENSION,
                            height: JOIN_PORT_SVG_DIMENSION,
                            view_box: JOIN_PORT_SVG_VIEW_BOX,

                            circle {
                                cx: JOIN_PORT_CIRCLE_CENTER,
                                cy: JOIN_PORT_CIRCLE_CENTER,
                                r: JOIN_PORT_CIRCLE_RADIUS,
                                fill: "var(--color-bg-secondary)",
                                stroke: "var(--color-accent, #4aa3ff)",
                                stroke_width: JOIN_PORT_STROKE_WIDTH,
                            }
                        }
                    }
                }

                // Sink-only nodes cannot provide downstream rows.
                if has_matched_output {
                    div {
                    class: "port-marker port-output",
                    "data-testid": "output-port-matched",
                    onmousedown: move |evt: Event<MouseData>| {
                        evt.stop_propagation();
                    },
                    onclick: move |evt: Event<MouseData>| {
                        evt.stop_propagation();
                        on_connector_click.call(FlowEndpoint::new(
                            output_nid.clone(),
                            PortRole::MatchedOutput,
                        ));
                    },

                    svg {
                        class: "port-circle-svg",
                        width: "14",
                        height: "14",
                        view_box: "0 0 14 14",

                        circle {
                            cx: "7",
                            cy: "7",
                            r: "6",
                            fill: "var(--color-bg-secondary)",
                            stroke: "var(--color-border-primary)",
                            stroke_width: "1.5",
                        }
                    }

                    // Fan-out badge: count of downstream consumers
                    if fanout_count > 1 {
                        span {
                            class: "fanout-badge",
                            "data-testid": "fanout-badge-{fanout_count}",
                            "{fanout_count}"
                        }
                    }
                }
                }

                // Unmatched output port — only for ConditionalSplit nodes
                if has_split {
                    div {
                        class: "port-marker port-output port-unmatched",
                        "data-testid": "output-port-unmatched",
                        title: "Unmatched output",
                        onmousedown: move |evt: Event<MouseData>| {
                            evt.stop_propagation();
                        },
                        onclick: move |evt: Event<MouseData>| {
                            evt.stop_propagation();
                            on_connector_click.call(FlowEndpoint::new(
                                unmatched_nid.clone(),
                                PortRole::UnmatchedOutput,
                            ));
                        },

                        svg {
                            class: "port-circle-svg",
                            width: "14",
                            height: "14",
                            view_box: "0 0 14 14",

                            circle {
                                cx: "7",
                                cy: "7",
                                r: "6",
                                fill: "var(--color-bg-secondary)",
                                stroke: "var(--color-warning, #e8a838)",
                                stroke_width: "1.5",
                            }
                        }
                    }
                }
            }
        }
    }
}
