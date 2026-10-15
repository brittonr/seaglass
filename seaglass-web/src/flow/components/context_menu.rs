//! Context menu component for the flow canvas.
//!
//! Rendered as a sibling of the canvas container. Menu items set a
//! `PendingMenuAction` in `VisualGraphState` and close the menu.
//! FlowCanvas's onclick handler consumes the action.

use crate::flow::state::VisualGraphState;
use dioxus::prelude::*;
use seaglass_ui_model::flow::state::{ContextMenuState, ContextMenuTarget, PendingMenuAction};

struct MenuItem {
    label: &'static str,
    action_id: &'static str,
}

#[derive(Clone, Copy)]
struct MenuTargetFlags {
    has_input: bool,
    has_split: bool,
}

fn menu_items_for_target(target: &ContextMenuTarget, flags: MenuTargetFlags) -> Vec<MenuItem> {
    match target {
        ContextMenuTarget::Canvas => vec![MenuItem {
            label: "Add Node",
            action_id: "add-node",
        }],
        ContextMenuTarget::Node(_) => {
            let mut items = vec![MenuItem {
                label: "Delete Node",
                action_id: "delete-node",
            }];
            if flags.has_input {
                if flags.has_split {
                    items.push(MenuItem {
                        label: "Disconnect Matched",
                        action_id: "disconnect",
                    });
                    items.push(MenuItem {
                        label: "Disconnect Unmatched",
                        action_id: "disconnect",
                    });
                } else {
                    items.push(MenuItem {
                        label: "Disconnect",
                        action_id: "disconnect",
                    });
                }
            }
            items
        }
    }
}

fn build_action(action_id: &str, menu_state: &ContextMenuState) -> Option<PendingMenuAction> {
    match action_id {
        "add-node" => Some(PendingMenuAction::AddNode {
            world_x: menu_state.world_pos.x,
            world_y: menu_state.world_pos.y,
        }),
        "delete-node" => {
            if let ContextMenuTarget::Node(ref nid) = menu_state.target {
                Some(PendingMenuAction::DeleteNode {
                    node_id: nid.clone(),
                })
            } else {
                None
            }
        }
        "disconnect" => {
            if let ContextMenuTarget::Node(ref nid) = menu_state.target {
                Some(PendingMenuAction::Disconnect {
                    node_id: nid.clone(),
                })
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Context menu — sets pending action and closes menu on click.
#[component]
pub fn CanvasContextMenu(
    menu_state: ContextMenuState,
    has_input: bool,
    has_split: bool,
    canvas_width: f32,
    canvas_height: f32,
    mut visual_state: Signal<VisualGraphState>,
) -> Element {
    let items = menu_items_for_target(
        &menu_state.target,
        MenuTargetFlags {
            has_input,
            has_split,
        },
    );

    let menu_width = 160.0_f32;
    let menu_height = (items.len() as f32) * 30.0 + 8.0;
    let menu_x = if menu_state.screen_x + menu_width > canvas_width {
        (menu_state.screen_x - menu_width).max(0.0)
    } else {
        menu_state.screen_x.max(0.0)
    };
    let menu_y = if menu_state.screen_y + menu_height > canvas_height {
        (menu_state.screen_y - menu_height).max(0.0)
    } else {
        menu_state.screen_y.max(0.0)
    };

    rsx! {
        div {
            class: "canvas-context-menu",
            style: "left: {menu_x}px; top: {menu_y}px;",
            tabindex: -1,
            onmounted: move |evt| async move {
                if let Err(error) = evt.data().set_focus(true).await {
                    tracing::debug!("Context menu focus setup skipped: {error}");
                }
            },
            onkeydown: move |evt: Event<KeyboardData>| {
                if evt.key() == Key::Escape {
                    let mut state = visual_state.write();
                    state.context_menu = None;
                    state.pending_menu_action = None;
                }
            },

            {items.iter().map(|item| {
                let action_id = item.action_id.to_string();
                let ms = menu_state.clone();
                rsx! {
                    div {
                        key: "{item.action_id}",
                        class: "canvas-context-menu-item",
                        "data-testid": "context-menu-{item.action_id}",
                        onmousedown: move |_evt: Event<MouseData>| {
                            // Set pending action + close menu in one write.
                            // The onclick on FlowCanvas's root div (which fires
                            // next in the same click sequence) executes the command.
                            let action = build_action(&action_id, &ms);
                            let mut state = visual_state.write();
                            state.pending_menu_action = action;
                            state.context_menu = None;
                        },
                        "{item.label}"
                    }
                }
            })}
        }
    }
}
