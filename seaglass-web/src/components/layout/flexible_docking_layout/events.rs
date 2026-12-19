//! Event handler factories for the docking layout
//!
//! This module provides functions that create event handlers for:
//! - Split resize operations (mouse move/up on overlay)
//! - Drag operations (mouse move/up on main container)
//! - Window resize handling
//! - Keyboard shortcuts

use dioxus::prelude::*;
use docking_layout::flexible_layout::{LayoutOperation, NodeId, SplitDirection};

use crate::services::flexible_docking_service::FlexibleDockingService;

use super::zones::{find_zone_at_point, ZonePoint};

const CLICK_DRIFT_PX: f32 = 4.0;
const MIN_SPLIT_RATIO: f32 = 0.1;
const MAX_SPLIT_RATIO: f32 = 0.9;
/// Step size for keyboard-driven split resize (ratio units per keystroke).
const KEYBOARD_RESIZE_STEP: f32 = 0.02;

struct SplitResizeArgs<'a> {
    docking_service: &'a FlexibleDockingService,
    split_id: String,
    direction: SplitDirection,
    x: f32,
    y: f32,
    vp: Signal<(f32, f32)>,
}

pub struct OverlayMouseMoveArgs<'a> {
    pub docking_service: &'a FlexibleDockingService,
    pub active_split: Signal<Option<(String, SplitDirection)>>,
    pub vp: Signal<(f32, f32)>,
    pub last: Signal<(f32, f32)>,
}

pub struct DragMouseMoveArgs<'a> {
    pub docking_service: &'a FlexibleDockingService,
    pub hovered_zone: Signal<Option<String>>,
    pub active_split: Signal<Option<(String, SplitDirection)>>,
    pub vp: Signal<(f32, f32)>,
    pub last: Signal<(f32, f32)>,
}

fn try_layout_undo(docking_service: &FlexibleDockingService) {
    if !docking_service.executor.read().can_undo() {
        return;
    }

    let mut service = *docking_service;
    if let Err(error) = service.undo() {
        tracing::error!("Failed to undo layout: {error}");
    }
}

fn try_layout_redo(docking_service: &FlexibleDockingService) {
    if !docking_service.executor.read().can_redo() {
        return;
    }

    let mut service = *docking_service;
    if let Err(error) = service.redo() {
        tracing::error!("Failed to redo layout: {error}");
    }
}

// =============================================================================
// Pure functions (Functional Core)
// =============================================================================

/// Create the mouse move handler for the overlay (handles split resizing)
pub fn create_overlay_mouse_move_handler(
    args: OverlayMouseMoveArgs<'_>,
) -> impl FnMut(Event<MouseData>) {
    debug_assert!((args.last)().0.is_finite());
    debug_assert!((args.last)().1.is_finite());

    let docking_service = *args.docking_service;
    let mut last = args.last;
    let active_split = args.active_split;
    let vp = args.vp;
    move |evt: Event<MouseData>| {
        if let Some((split_id, direction)) = active_split() {
            let coords = evt.client_coordinates();
            let x = coords.x as f32;
            let y = coords.y as f32;

            handle_split_resize(SplitResizeArgs {
                docking_service: &docking_service,
                split_id,
                direction,
                x,
                y,
                vp,
            });

            last.set((x, y));
        }
    }
}

/// Create the mouse up handler for the overlay (ends split resizing)
pub fn create_overlay_mouse_up_handler(
    active_split: Signal<Option<(String, SplitDirection)>>,
) -> impl FnMut(Event<MouseData>) {
    let mut active_split = active_split;
    move |evt: Event<MouseData>| {
        if active_split().is_some() {
            active_split.set(None);
            evt.stop_propagation();
        }
    }
}

/// Create the mouse move handler for drag operations on the main container.
///
/// Also handles split resize as a fallback: between mousedown on a split
/// handle and the next Dioxus render, the overlay still has
/// `pointer-events: none`, so mousemove events land here instead.
pub fn create_drag_mouse_move_handler(args: DragMouseMoveArgs<'_>) -> impl FnMut(Event<MouseData>) {
    debug_assert!((args.last)().0.is_finite());
    debug_assert!((args.last)().1.is_finite());

    let docking_service = *args.docking_service;
    let mut hovered_zone = args.hovered_zone;
    let active_split = args.active_split;
    let mut last = args.last;
    let vp = args.vp;
    move |e: Event<MouseData>| {
        let coords = e.client_coordinates();
        let x = coords.x as f32;
        let y = coords.y as f32;

        // Fallback: handle split resize if active_split is set but the
        // overlay hasn't re-rendered with pointer-events: auto yet.
        if let Some((split_id, direction)) = active_split() {
            let (sx, sy) = *last.peek();
            let dx = (x - sx).abs();
            let dy = (y - sy).abs();
            if dx > CLICK_DRIFT_PX || dy > CLICK_DRIFT_PX {
                handle_split_resize(SplitResizeArgs {
                    docking_service: &docking_service,
                    split_id,
                    direction,
                    x,
                    y,
                    vp,
                });
                last.set((x, y));
            }
            return;
        }

        let drag_state = docking_service.drag_state.read();
        if drag_state.is_none() {
            return;
        }
        drop(drag_state);

        docking_service.clone().update_drag_position(x, y);

        let current_layout = docking_service.rendered_layout.read();
        let zone_at_point = if let Some(layout) = current_layout.as_ref() {
            find_zone_at_point(layout, ZonePoint { x, y })
        } else {
            None
        };
        drop(current_layout);

        if let Some(zone_id) = zone_at_point {
            if let Some(legacy_name) = docking_service.adapter.read().get_legacy_name(&zone_id) {
                let current_hovered = hovered_zone();
                if current_hovered.as_ref() != Some(legacy_name) {
                    hovered_zone.set(Some(legacy_name.clone()));
                }
            }
        } else if hovered_zone().is_some() {
            hovered_zone.set(None);
        }
    }
}

/// Shared logic for computing new ratio and executing a ResizeSplit operation.
fn handle_split_resize(args: SplitResizeArgs<'_>) {
    debug_assert!(args.x.is_finite());
    debug_assert!(args.y.is_finite());

    let SplitResizeArgs {
        docking_service,
        split_id,
        direction,
        x,
        y,
        vp,
    } = args;
    let new_ratio = {
        let rendered = docking_service.rendered_layout.read();
        let parent_bounds = rendered.as_ref().and_then(|layout| {
            layout
                .split_handles
                .iter()
                .find(|h| h.id.0 == split_id)
                .map(|h| h.parent_bounds)
        });

        if let Some(bounds) = parent_bounds {
            match direction {
                SplitDirection::Horizontal => {
                    ((x - bounds.x) / bounds.width).clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO)
                }
                SplitDirection::Vertical => {
                    ((y - bounds.y) / bounds.height).clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO)
                }
            }
        } else {
            return;
        }
    };

    let mut service = *docking_service;
    let result = service.execute_operation(LayoutOperation::ResizeSplit {
        split_id: NodeId(split_id),
        new_ratio,
    });

    if result.is_ok() {
        let (w, h) = vp();
        service.update_rendered_layout(w, h);
    }
}

/// Create the mouse up handler for drag operations on the main container
pub fn create_drag_mouse_up_handler(
    docking_service: &FlexibleDockingService,
    active_split: Signal<Option<(String, SplitDirection)>>,
    hovered_zone: Signal<Option<String>>,
) -> impl FnMut(Event<MouseData>) {
    debug_assert!(hovered_zone().as_ref().is_none_or(|name| !name.is_empty()));
    debug_assert!(active_split().as_ref().is_none_or(|(id, _)| !id.is_empty()));

    let docking_service = *docking_service;
    let mut hovered_zone = hovered_zone;
    let mut active_split = active_split;
    move |e: Event<MouseData>| {
        let mut service = docking_service;
        let has_drag_state = service.drag_state.read().is_some();

        if has_drag_state {
            e.stop_propagation();
            e.prevent_default();

            let hovered_zone_value = hovered_zone();
            if let Some(hovered) = hovered_zone_value {
                let target = docking_layout::DropTarget {
                    zone_id: hovered,
                    position: docking_layout::DockPosition::Center,
                    insert_index: None,
                };
                if let Err(e) = service.clone().handle_drop(target) {
                    tracing::error!("Failed to handle drop: {e}");
                }
            } else {
                service.end_drag();
            }

            hovered_zone.set(None);
        } else if active_split().is_some() {
            active_split.set(None);
            e.stop_propagation();
        }
    }
}

/// Create the keydown handler for keyboard shortcuts.
///
/// Handles:
/// - Ctrl+Z / Ctrl+Y: undo/redo
/// - Ctrl+F12: toggle debug
/// - Arrow keys: resize the keyboard-selected split handle
/// - Escape: deselect the selected split handle
pub fn create_keydown_handler(
    docking_service: &FlexibleDockingService,
    show_debug: Signal<bool>,
    selected_split: Signal<Option<(String, SplitDirection)>>,
    vp: Signal<(f32, f32)>,
) -> impl FnMut(KeyboardEvent) {
    debug_assert!(vp().0 >= 0.0);
    debug_assert!(vp().1 >= 0.0);

    let docking_service = *docking_service;
    let mut show_debug = show_debug;
    let mut selected_split = selected_split;
    move |e: KeyboardEvent| {
        if e.data().key() == Key::F12 && e.data().modifiers().ctrl() {
            show_debug.set(!show_debug());
        }

        if e.data().key() == Key::Escape {
            if selected_split().is_some() {
                selected_split.set(None);
                e.stop_propagation();
                return;
            }
        }

        if let Some((ref split_id, direction)) = selected_split() {
            let delta = match (direction, e.data().key()) {
                (SplitDirection::Horizontal, Key::ArrowLeft) => Some(-KEYBOARD_RESIZE_STEP),
                (SplitDirection::Horizontal, Key::ArrowRight) => Some(KEYBOARD_RESIZE_STEP),
                (SplitDirection::Vertical, Key::ArrowUp) => Some(-KEYBOARD_RESIZE_STEP),
                (SplitDirection::Vertical, Key::ArrowDown) => Some(KEYBOARD_RESIZE_STEP),
                _ => None,
            };

            if let Some(delta) = delta {
                e.prevent_default();
                e.stop_propagation();
                resize_selected_split(&docking_service, split_id, delta, vp);
                return;
            }
        }

        if e.data().modifiers().ctrl() {
            match e.data().key() {
                Key::Character(c) if c == "z" => try_layout_undo(&docking_service),
                Key::Character(c) if c == "y" => try_layout_redo(&docking_service),
                _ => {}
            }
        }
    }
}

/// Apply a delta to the selected split's current ratio.
fn resize_selected_split(
    docking_service: &FlexibleDockingService,
    split_id: &str,
    delta: f32,
    vp: Signal<(f32, f32)>,
) {
    debug_assert_ne!(split_id.len(), 0);
    debug_assert!(delta.is_finite());

    let current_ratio = {
        let rendered = docking_service.rendered_layout.read();
        rendered.as_ref().and_then(|layout| {
            let handle = layout.split_handles.iter().find(|h| h.id.0 == split_id)?;
            let ratio = match handle.direction {
                SplitDirection::Horizontal => {
                    (handle.rect.x + handle.rect.width / 2.0 - handle.parent_bounds.x)
                        / handle.parent_bounds.width
                }
                SplitDirection::Vertical => {
                    (handle.rect.y + handle.rect.height / 2.0 - handle.parent_bounds.y)
                        / handle.parent_bounds.height
                }
            };
            Some(ratio)
        })
    };

    let Some(ratio) = current_ratio else { return };
    let new_ratio = (ratio + delta).clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO);

    let mut service = *docking_service;
    let result = service.execute_operation(LayoutOperation::ResizeSplit {
        split_id: NodeId(split_id.to_string()),
        new_ratio,
    });

    if result.is_ok() {
        let (w, h) = *vp.peek();
        service.update_rendered_layout(w, h);
    }
}
