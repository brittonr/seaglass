//! Tree visualization component for layout structure display.
//!
//! Why a separate module: The tree visualization handles recursive rendering
//! of the layout node hierarchy. This complexity warrants isolation to keep
//! the main orchestrator focused on composition rather than rendering logic.

use dioxus::prelude::*;
use docking_layout::flexible_layout::{LayoutNode, SplitDirection};

/// Renders a single zone node in the layout tree.
///
/// Why separate from split/container: Each node type has distinct rendering
/// requirements. Splitting by type keeps each function under the 70-line limit.
#[component]
fn ZoneNodeViz(
    id: String,
    panels: Vec<String>,
    is_selected: bool,
    on_select: EventHandler<String>,
) -> Element {
    let zone_id = id.clone();

    rsx! {
        div {
            class: if is_selected { "tree-node zone selected" } else { "tree-node zone" },
            "data-testid": "layout-tree-viz",
            onclick: move |e| {
                e.stop_propagation();
                on_select.call(zone_id.clone());
            },

            div { class: "node-icon", "[]" }
            div { class: "node-label", "Zone: {id}" }

            if !panels.is_empty() {
                div {
                    class: "node-details",
                    for panel in &panels {
                        div { key: "{panel}", class: "panel-item", "{panel}" }
                    }
                }
            }
        }
    }
}

/// Renders a split node with its children recursively.
#[component]
fn SplitNodeViz(
    id: String,
    direction: SplitDirection,
    first: LayoutNode,
    second: LayoutNode,
    selected_zone: Signal<Option<String>>,
    on_select: EventHandler<String>,
) -> Element {
    let node_id = id.clone();
    let is_selected = selected_zone().as_ref().is_some_and(|s| s == &id);
    let icon = if matches!(direction, SplitDirection::Horizontal) {
        "[-]"
    } else {
        "[+]"
    };

    rsx! {
        div {
            class: if is_selected { "tree-node split selected" } else { "tree-node split" },
            onclick: move |e| {
                e.stop_propagation();
                on_select.call(node_id.clone());
            },

            div { class: "node-icon", "{icon}" }
            div { class: "node-label", "Split: {direction:?}" }

            div {
                class: "tree-children",
                LayoutTreeViz {
                    node: first.clone(),
                    selected_zone: selected_zone,
                    on_select: on_select,
                }
                LayoutTreeViz {
                    node: second.clone(),
                    selected_zone: selected_zone,
                    on_select: on_select,
                }
            }
        }
    }
}

/// Renders a container node with its child nodes.
#[component]
fn ContainerNodeViz(
    id: String,
    layout: String,
    child_nodes: Vec<LayoutNode>,
    selected_zone: Signal<Option<String>>,
    on_select: EventHandler<String>,
) -> Element {
    let node_id = id.clone();
    let is_selected = selected_zone().as_ref().is_some_and(|s| s == &id);

    rsx! {
        div {
            class: if is_selected { "tree-node container selected" } else { "tree-node container" },
            onclick: move |e| {
                e.stop_propagation();
                on_select.call(node_id.clone());
            },

            div { class: "node-icon", "[#]" }
            div { class: "node-label", "Container: {layout}" }

            div {
                class: "tree-children",
                for (idx, child) in child_nodes.iter().enumerate() {
                    LayoutTreeViz {
                        key: "{idx}",
                        node: child.clone(),
                        selected_zone: selected_zone,
                        on_select: on_select,
                    }
                }
            }
        }
    }
}

/// Layout tree visualization component - dispatches to node-specific renderers.
///
/// Why pattern matching at top level: Keeps the main component as a simple
/// dispatcher, delegating actual rendering to specialized sub-components.
#[component]
pub fn LayoutTreeViz(
    node: LayoutNode,
    selected_zone: Signal<Option<String>>,
    on_select: EventHandler<String>,
) -> Element {
    match node {
        LayoutNode::Zone { id, content, .. } => {
            let is_selected = selected_zone().as_ref().is_some_and(|s| s == &id.0);

            rsx! {
                ZoneNodeViz {
                    id: id.0,
                    panels: content.panels.clone(),
                    is_selected: is_selected,
                    on_select: on_select,
                }
            }
        }

        LayoutNode::Split {
            id,
            direction,
            first,
            second,
            ..
        } => {
            rsx! {
                SplitNodeViz {
                    id: id.0,
                    direction: direction,
                    first: first.as_ref().clone(),
                    second: second.as_ref().clone(),
                    selected_zone: selected_zone,
                    on_select: on_select,
                }
            }
        }

        LayoutNode::Container {
            id,
            layout,
            children,
            ..
        } => {
            rsx! {
                ContainerNodeViz {
                    id: id.0,
                    layout: format!("{layout:?}"),
                    child_nodes: children,
                    selected_zone: selected_zone,
                    on_select: on_select,
                }
            }
        }
    }
}
