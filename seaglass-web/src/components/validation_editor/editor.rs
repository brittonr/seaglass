//! Imperative shell: validation editor component with clean separation of concerns.

use crate::commands::CommandHistory;
use crate::models::DataChannel;
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;

/// Main validation editor component — minimal shell (full editor removed as dead code).
#[component]
pub fn ValidationEditor(
    node_id: String,
    visible: Signal<bool>,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history: Radio<CommandHistory, DataChannel>,
) -> Element {
    if !visible() {
        return rsx! { div {} };
    }

    drop((node_id, global_radio, command_history));

    rsx! {
        div {
            class: "validation-editor-inline",
            "data-testid": "validation-editor",
            div {
                class: "validation-editor-content",
                p { "ValidationEditor component implementation removed - dead code" }
            }
        }
    }
}
