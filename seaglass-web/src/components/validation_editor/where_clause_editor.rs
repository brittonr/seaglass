//! This component is deprecated - we no longer support the where_clause editor
//! Users should use the new validation list component instead

use crate::commands::CommandHistory;
use crate::models::DataChannel;
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;

/// Deprecated validation editor - redirects to validation list
#[component]
pub fn WhereClauseValidationEditor(
    node_id: String,
    mut visible: Signal<bool>,
    mut global_radio: Radio<Pipeline, DataChannel>,
    mut command_history: Radio<CommandHistory, DataChannel>,
) -> Element {
    // This component is deprecated
    visible.set(false);
    rsx! { div { "data-testid": "where-clause-editor" } }
}
