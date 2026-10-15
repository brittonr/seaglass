//! Split handle component for resizing zones
//!
//! This component renders resize handles between layout zones and handles
//! the mousedown event to initiate a resize operation.

use dioxus::prelude::*;

/// Component for split handles between zones
///
/// Renders a draggable handle that allows users to resize adjacent zones.
/// The handle changes cursor based on split direction (col-resize/row-resize).
///
/// ## Props
///
/// - `handle`: The split handle data (position, size, direction)
/// - `is_active`: Whether this handle is currently being dragged
/// - `active_split`: Signal to track the active split operation
/// - `last_mouse_pos`: Signal to track mouse position during resize
#[component]
pub fn SplitHandleComponent(
    handle: docking_layout::flexible_layout::SplitHandle,
    is_active: bool,
    active_split: Signal<Option<(String, docking_layout::flexible_layout::SplitDirection)>>,
    last_mouse_pos: Signal<(f32, f32)>,
    /// When true, a panel drag is in progress — block resize initiation.
    #[props(default = false)]
    is_dragging: bool,
    /// Whether this handle is keyboard-selected for arrow-key resize.
    #[props(default = false)]
    is_selected: bool,
    /// Signal for tracking which split is keyboard-selected.
    selected_split: Option<
        Signal<Option<(String, docking_layout::flexible_layout::SplitDirection)>>,
    >,
) -> Element {
    let handle_id = handle.id.0.clone();
    let handle_direction = handle.direction;

    rsx! {
        div {
            class: format!(
                "split-handle {} {}{}{}",
                match handle.direction {
                    docking_layout::flexible_layout::SplitDirection::Horizontal => "split-handle--horizontal horizontal",
                    docking_layout::flexible_layout::SplitDirection::Vertical => "split-handle--vertical vertical",
                },
                if is_active { " active" } else { "" },
                if is_selected { " selected" } else { "" },
                " split-handle"
            ),
            "data-testid": "split-handle",
            "data-handle-id": handle_id.clone(),
            "data-handle-x": handle.rect.x.to_string(),
            "data-handle-y": handle.rect.y.to_string(),
            "data-handle-width": handle.rect.width.to_string(),
            "data-handle-height": handle.rect.height.to_string(),
            style: format!(
                "position: absolute; left: {}px; top: {}px; width: {}px; height: {}px; cursor: {}; z-index: 10000; pointer-events: auto;",
                handle.rect.x, handle.rect.y, handle.rect.width, handle.rect.height,
                match handle.direction {
                    docking_layout::flexible_layout::SplitDirection::Horizontal => "col-resize",
                    docking_layout::flexible_layout::SplitDirection::Vertical => "row-resize",
                }
            ),

            onmousedown: {
                let id = handle_id.clone();
                let direction = handle_direction;
                move |e: Event<MouseData>| {
                    // Don't start resize if a panel drag is in progress
                    if is_dragging {
                        return;
                    }
                    e.prevent_default();
                    e.stop_propagation();

                    let coords = e.client_coordinates();
                    active_split.set(Some((id.clone(), direction)));
                    last_mouse_pos.set((coords.x as f32, coords.y as f32));

                    // Also select for keyboard resize. mousedown always
                    // fires on the handle (overlay has pointer-events:none
                    // at this point). If the user drags, the selection
                    // persists harmlessly; after drag ends they can use
                    // arrow keys immediately.
                    if let Some(mut sig) = selected_split {
                        sig.set(Some((id.clone(), direction)));
                    }
                }
            },
        }
    }
}
