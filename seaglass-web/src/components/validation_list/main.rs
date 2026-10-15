//! Imperative shell: main validation list component that combines form and table.

use crate::commands::CommandHistory;
use crate::components::error_fallback::ErrorFallback;
use crate::models::DataChannel;
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;

/// Main validation list component
#[component]
pub fn ValidationList() -> Element {
    let pipeline_radio = use_radio::<Pipeline, DataChannel>(DataChannel::NodeCreated);
    let command_history_radio = use_radio::<CommandHistory, DataChannel>(DataChannel::AppHistory);

    let pipeline_state = pipeline_radio.read();
    let node_id: Option<String> = pipeline_state.selected_node_id.clone();

    rsx! {
        ErrorBoundary {
            handle_error: |_errors: ErrorContext| {
                rsx! { ErrorFallback { panel_name: "Validation" } }
            },
            div {
                class: "validation-list validation-list-container",
                "data-testid": "validation-list",

                ValidationListHeader {
                    node_id: node_id.clone(),
                    pipeline_radio,
                    command_history_radio,
                }

                div {
                    class: "validation-list-content flex-1 overflow-auto",

                    if let Some(node_id) = node_id {
                        super::validation_form::ValidationForm {
                            node_id: node_id.clone(),
                            pipeline_radio,
                            command_history_radio,
                        }
                        super::validation_table::ValidationTable { node_id }
                    } else {
                        div {
                            class: "validation-list-empty",
                            p { class: "text-center", "Select a node to configure validation rules" }
                        }
                    }
                }
            }
        }
    }
}

/// Compact header — just the apply button, title is in the dock panel header
#[component]
fn ValidationListHeader(
    node_id: Option<String>,
    pipeline_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> Element {
    if let Some(ref current_node_id) = node_id {
        rsx! {
            div {
                class: "flex justify-end mb-xs",
                button {
                    class: "btn btn-primary btn-sm",
                    "data-testid": "validation-apply-button",
                    title: "Re-run validations and update highlights in the data table",
                    onclick: {
                        let node_id_clone = current_node_id.clone();
                        move |_| {
                            let mut pr = pipeline_radio;
                            let mut chr = command_history_radio;
                            if let Err(e) = crate::services::state::transform::apply_validations_for_node(
                                &node_id_clone, &mut pr, &mut chr,
                            ) {
                                tracing::error!("Failed to apply validations: {}", e);
                            }
                        }
                    },
                    "\u{25b6} Apply"
                }
            }
        }
    } else {
        rsx! {}
    }
}
