//! Layout history controls for undo/redo operations.
//!
//! Why a separate module: Undo/redo is a distinct concern from layout
//! manipulation and preset management. Isolating it enables future
//! enhancements like history visualization or keyboard shortcuts.

use crate::services::flexible_docking_service::FlexibleDockingService;
use dioxus::prelude::*;

/// Undo/redo button controls for layout history navigation.
///
/// Why simple buttons without state: The undo/redo state lives in the
/// FlexibleDockingService. This component is a stateless view that
/// triggers service methods directly.
#[component]
pub fn LayoutHistory(docking_service: FlexibleDockingService) -> Element {
    let docking_service_undo = docking_service;
    let docking_service_redo = docking_service;

    rsx! {
        div {
            class: "layout-history",
            "data-testid": "layout-history",
            h4 { "Layout History" }

            div {
                class: "history-buttons",
                button {
                    class: "btn btn-secondary",
                    onclick: move |_| {
                        let mut service = docking_service_undo.clone();
                        if let Err(e) = service.undo() {
                            tracing::error!("Failed to undo layout: {e}");
                        }
                    },
                    "<- Undo"
                }

                button {
                    class: "btn btn-secondary",
                    onclick: move |_| {
                        let mut service = docking_service_redo.clone();
                        if let Err(e) = service.redo() {
                            tracing::error!("Failed to redo layout: {e}");
                        }
                    },
                    "-> Redo"
                }
            }
        }
    }
}
