//! Data tables module - displays DataFrame content with validation highlighting
//!
//! This module provides components for rendering data tables with:
//! - Column type display and conversion
//! - Validation error highlighting
//! - Row/column selection
//! - Virtual scrolling for large datasets

mod empty_states;
mod header;
mod profile_row;
mod row;
mod section;
mod table;

// Re-export main components
pub use self::section::NodeDataView;

use crate::hooks::use_node_data_radios;
use dioxus::prelude::*;

use self::empty_states::{NoNodeSelected, NodeNotFound};

#[derive(Clone, Copy, PartialEq)]
pub struct TableSelectionSignals {
    pub selected_row: Signal<Option<usize>>,
    pub selected_col: Signal<Option<usize>>,
    pub hovered_col: Signal<Option<usize>>,
}

/// Main data tables component - entry point for displaying node data
#[allow(non_snake_case)]
#[component]
pub fn Dtables() -> Element {
    crate::diagnostics::component_render(crate::diagnostics::ComponentRender {
        component: "Dtables",
        message: "Starting render",
    });

    let (global_radio, command_history_radio) = use_node_data_radios();

    let selected_row = use_signal(|| None::<usize>);
    let selected_col = use_signal(|| None::<usize>);
    let hovered_col = use_signal(|| None::<usize>);

    // Read the pipeline state
    let pipeline_state = global_radio.read();
    let selected_node_id = pipeline_state.selected_node_id.clone();
    #[cfg(feature = "debug")]
    let file_loaded = pipeline_state.file_loaded;
    let selection = TableSelectionSignals {
        selected_row,
        selected_col,
        hovered_col,
    };
    if let Some(node_id) = &selected_node_id {
        debug_assert!(!node_id.is_empty());
    }
    debug_assert!(pipeline_state
        .pipeline
        .iter()
        .all(|node| !node.id.is_empty()));

    #[cfg(feature = "debug")]
    crate::diagnostics::state_observation(
        "Dtables",
        format!(
            "State: selected_node_id={:?}, file_loaded={}, nodes_count={}",
            selected_node_id,
            file_loaded,
            pipeline_state.pipeline.len()
        ),
    );

    rsx! {
        div {
            class: "output-dataframe-section",
            "data-testid": "data-tables",

            {
                let cmd_history_radio = command_history_radio;
                match selected_node_id {
                Some(node_id) => {
                    if let Some(node) = pipeline_state.get_node_by_id(&node_id) {
                        let output_df = node.output_df.clone();
                        let input_df = node.input_df.clone();
                        let vr = node.validation_report.clone();

                        rsx! {
                            NodeDataView {
                                node_id: node_id.clone(),
                                output_df: output_df,
                                input_df: input_df,
                                vr: vr,
                                selection,
                                global_radio,
                                command_history_radio: cmd_history_radio,
                            }
                        }
                    } else {
                        rsx! { NodeNotFound { node_id } }
                    }
                }
                None => {
                    rsx! { NoNodeSelected {} }
                }
            }}
        }
    }
}
