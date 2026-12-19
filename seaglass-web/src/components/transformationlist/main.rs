//! TransformationList orchestrating component.

use dioxus::prelude::*;
use seaglass_viewmodel::display::domain_types::FrameHandle;

type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;
type HistoryRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;

#[derive(Clone, Copy, PartialEq)]
enum TabMode {
    Transformations,
    ColumnManagement,
}

#[component]
pub fn TransformationList() -> Element {
    crate::diagnostics::component_render(crate::diagnostics::ComponentRender {
        component: "TransformationList",
        message: "Starting render",
    });
    let (node_radio, cmd_radio) = crate::hooks::use_pipeline_radios_mut();
    let active_tab = use_signal(|| TabMode::Transformations);
    let pipeline_state = node_radio.read();

    let Some(node_id) = pipeline_state.selected_node_id.as_ref() else {
        return super::helpers::render_empty_state(
            "Select a node to view and edit transformations",
        );
    };
    let Some(node_index) = pipeline_state.find_node_index(node_id) else {
        return super::helpers::render_empty_state("Node not found");
    };
    let Some(node) = pipeline_state.get_node(node_index).cloned() else {
        return super::helpers::render_empty_state("Node not found");
    };
    let Ok(node_storage_index) = usize::try_from(node_index) else {
        tracing::error!("Node index does not fit in usize");
        return super::helpers::render_empty_state("Node index is too large");
    };
    let Ok(node_index_u32) = u32::try_from(node_index) else {
        tracing::error!("Node index does not fit in u32");
        return super::helpers::render_empty_state("Node index is too large");
    };

    let input_df = crate::services::node_data_service::get_input_dataframe(
        node_storage_index,
        &pipeline_state,
    );
    let (file_loaded, original_df) = (
        pipeline_state.file_loaded,
        pipeline_state.original_df.clone(),
    );
    let avail_trans = use_memo(|| {
        crate::services::transformation_registry_service::get_available_transformation_names()
    });
    let avail_cols = use_memo({
        let out = node.output_df.clone();
        move || {
            let input_columns =
                crate::services::node_data_service::get_columns_from_dataframe(input_df.as_ref());
            let output_columns =
                crate::services::node_data_service::get_columns_from_dataframe(out.as_ref());
            let original_columns = if file_loaded {
                crate::services::node_data_service::get_columns_from_dataframe(Some(&original_df))
            } else {
                Vec::new()
            };
            let facts = seaglass_viewmodel::display::node_ui_logic::AvailableColumnFacts {
                input_columns: Some(input_columns.as_slice()),
                output_columns: Some(output_columns.as_slice()),
                original_columns: original_columns.as_slice(),
                file_loaded,
            };
            match seaglass_viewmodel::display::node_ui_logic::compute_available_columns_checked(
                facts,
            ) {
                Ok(columns) => columns,
                Err(error) => {
                    tracing::warn!(
                        ?error,
                        "invalid available column facts; hiding column choices"
                    );
                    Vec::new()
                }
            }
        }
    });

    rsx! {
        ErrorBoundary {
            handle_error: |_errors: ErrorContext| {
                rsx! { crate::components::error_fallback::ErrorFallback { panel_name: "Transformations" } }
            },
            div {
                class: "transformation-view-container compact",
                "data-testid": "node-config-panel",
                TransformationTabBar {
                    node_name: node.name.clone(),
                    node_index: node_storage_index,
                    active_tab,
                    node_radio,
                    cmd_radio,
                }
                match active_tab() {
                    TabMode::Transformations => rsx! {
                        super::content::TransformationsTab {
                            node_id: node.id.to_string(),
                            node_index: node_index_u32,
                            node_name: node.name.clone(),
                            transformations: node.transformations.clone(),
                            available_transformations: avail_trans(),
                            available_columns: avail_cols(),
                            node_radio,
                            command_history_radio: cmd_radio,
                        }
                    },
                    TabMode::ColumnManagement => rsx! {
                        super::columns::ColumnManagementTab {
                            data_frame: node.output_df.as_ref().map(FrameHandle::from),
                            node_id: node.id.to_string(),
                            node_radio,
                            command_history_radio: cmd_radio,
                        }
                    },
                }
            }
        }
    }
}

#[component]
fn TransformationTabBar(
    node_name: String,
    node_index: usize,
    mut active_tab: Signal<TabMode>,
    mut node_radio: PipelineRadio,
    mut cmd_radio: HistoryRadio,
) -> Element {
    rsx! {
        div {
            class: "tabs",
            style: "display: flex; align-items: center;",
            button {
                class: if active_tab() == TabMode::Transformations { "tab active" } else { "tab" },
                "data-testid": "transformations-tab",
                onclick: move |_| active_tab.set(TabMode::Transformations),
                "Transforms"
            }
            button {
                class: if active_tab() == TabMode::ColumnManagement { "tab active" } else { "tab" },
                "data-testid": "columns-tab",
                onclick: move |_| active_tab.set(TabMode::ColumnManagement),
                "Columns"
            }
            span { class: "text-xs text-secondary", style: "margin-left: var(--space-sm);", "· {node_name}" }
            button {
                class: "btn btn-primary btn-sm",
                style: "margin-left: auto;",
                "data-testid": "apply-button",
                onclick: move |_| {
                    if let Err(error) = crate::services::state::transform::apply(
                        node_index,
                        &mut node_radio,
                        &mut cmd_radio,
                    ) {
                        tracing::error!("Failed to apply transformations: {error}");
                    }
                },
                "▶ Apply"
            }
        }
    }
}
