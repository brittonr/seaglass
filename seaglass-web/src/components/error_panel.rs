//! Imperative shell: error panel component for displaying pipeline errors.

use crate::models::DataChannel;
use crate::services::state::port::PipelineSelectionHandle;
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;
use seaglass_ui::components::buttons::{Button, ButtonSize, ButtonVariant};
use seaglass_viewmodel::display::error_panel_logic::{
    collect_pipeline_errors, error_suggestions, format_error_report_csv, group_errors_by_type,
    PipelineError,
};

fn collect_error_panel_errors(pipeline: &Pipeline) -> Vec<PipelineError> {
    collect_pipeline_errors(pipeline, crate::time::local_timestamp())
}

const CLOSE_ICON_LABEL: &str = "✕";
const CLOSE_PANEL_LABEL: &str = "Close";
const ERROR_PANEL_EXPORT_TEST_ID: &str = "error-panel-export-report";
const ERROR_PANEL_FOOTER_CLOSE_TEST_ID: &str = "error-panel-footer-close";
const ERROR_PANEL_HEADER_CLOSE_TEST_ID: &str = "error-panel-header-close";
const EXPORT_REPORT_LABEL: &str = "📥 Export Report";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ErrorPanelButtonModel {
    label: &'static str,
    variant: ButtonVariant,
    scale: ButtonSize,
    is_disabled: bool,
    testid: &'static str,
}

fn error_report_filename() -> String {
    format!(
        "pipeline_errors_{}.csv",
        crate::time::local_filename_timestamp()
    )
}

fn export_report_button_model(error_count: usize) -> ErrorPanelButtonModel {
    ErrorPanelButtonModel {
        label: EXPORT_REPORT_LABEL,
        variant: ButtonVariant::Secondary,
        scale: ButtonSize::Medium,
        is_disabled: error_count == 0,
        testid: ERROR_PANEL_EXPORT_TEST_ID,
    }
}

fn footer_close_button_model() -> ErrorPanelButtonModel {
    ErrorPanelButtonModel {
        label: CLOSE_PANEL_LABEL,
        variant: ButtonVariant::Primary,
        scale: ButtonSize::Medium,
        is_disabled: false,
        testid: ERROR_PANEL_FOOTER_CLOSE_TEST_ID,
    }
}

fn header_close_button_model() -> ErrorPanelButtonModel {
    ErrorPanelButtonModel {
        label: CLOSE_ICON_LABEL,
        variant: ButtonVariant::Secondary,
        scale: ButtonSize::Small,
        is_disabled: false,
        testid: ERROR_PANEL_HEADER_CLOSE_TEST_ID,
    }
}

/// A comprehensive error panel that displays all errors across the pipeline
#[component]
pub fn ErrorPanel(
    is_panel_visible: bool,
    on_close: EventHandler<()>,
    pipeline_radio: Radio<Pipeline, DataChannel>,
) -> Element {
    if !is_panel_visible {
        return rsx! {};
    }

    let pipeline = pipeline_radio.read();
    let errors = collect_error_panel_errors(&pipeline);
    let error_count = errors.len();

    let export_button = export_report_button_model(error_count);
    let close_button = footer_close_button_model();

    rsx! {
        div {
            class: "error-panel-overlay",
            onclick: move |_| on_close.call(()),
            div {
                class: "error-panel", "data-testid": "error-panel",
                onclick: move |e| e.stop_propagation(),
                ErrorPanelHeader { error_count, on_close: on_close.clone() }
                ErrorPanelBody { errors: errors.clone(), selection_handle: PipelineSelectionHandle::new(pipeline_radio) }
                div { class: "error-panel-footer",
                    Button {
                        variant: export_button.variant,
                        scale: export_button.scale,
                        is_disabled: export_button.is_disabled,
                        testid: Some(export_button.testid),
                        onclick: move |_| export_error_report(&errors),
                        {export_button.label}
                    }
                    Button {
                        variant: close_button.variant,
                        scale: close_button.scale,
                        is_disabled: close_button.is_disabled,
                        testid: Some(close_button.testid),
                        onclick: move |_| on_close.call(()),
                        {close_button.label}
                    }
                }
            }
        }
    }
}

/// Error panel header with title and close button
#[component]
fn ErrorPanelHeader(error_count: usize, on_close: EventHandler<()>) -> Element {
    let close_button = header_close_button_model();

    rsx! {
        div { class: "error-panel-header",
            h3 { class: "error-panel-title", "🚨 Pipeline Errors ({error_count})" }
            Button {
                variant: close_button.variant,
                scale: close_button.scale,
                class: "btn-close",
                testid: Some(close_button.testid),
                onclick: move |_| on_close.call(()),
                {close_button.label}
            }
        }
    }
}

/// Error panel body: empty state or grouped error list
#[component]
fn ErrorPanelBody(
    errors: Vec<PipelineError>,
    selection_handle: PipelineSelectionHandle,
) -> Element {
    rsx! {
        div { class: "error-panel-content",
            if errors.is_empty() {
                div { class: "no-errors", "✅ No errors in the pipeline" }
            } else {
                {
                    let grouped = group_errors_by_type(&errors);
                    rsx! {
                        div { class: "error-groups",
                            for group in grouped {
                                ErrorGroup {
                                    key: "{group.title}", title: group.title, icon: group.icon,
                                    errors: group.errors, selection_handle,
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Component to display a group of errors
#[component]
fn ErrorGroup(
    title: &'static str,
    icon: &'static str,
    errors: Vec<PipelineError>,
    selection_handle: PipelineSelectionHandle,
) -> Element {
    rsx! {
        div {
            class: "error-group",

            h4 {
                class: "error-group-title",
                "{icon} {title} ({errors.len()})"
            }

            div {
                class: "error-list",
                for error in errors {
                    ErrorItem {
                        key: "{error.node_id}_{error.message}",
                        error: error.clone(),
                        selection_handle,
                    }
                }
            }
        }
    }
}

/// Component to display a single error
#[component]
fn ErrorItem(error: PipelineError, selection_handle: PipelineSelectionHandle) -> Element {
    let mut expanded = use_signal(|| false);

    let navigate_to_node = move |_| {
        let _result = selection_handle.select_node(&error.node_id);
    };

    rsx! {
        div {
            class: "error-item",

            div {
                class: "error-header",
                onclick: move |_| { expanded.set(!expanded()); },

                span {
                    class: "error-node",
                    "Node #{error.node_index + 1}: {error.node_name}"
                }

                Button {
                    variant: ButtonVariant::Secondary,
                    scale: ButtonSize::Small,
                    class: "btn-text",
                    onclick: navigate_to_node,
                    "→"
                }
            }

            div {
                class: "error-message",
                "{error.message}"
            }

            if expanded() {
                div {
                    class: "error-details",

                    if let Some(context) = &error.context {
                        div {
                            class: "error-context",
                            "Context: {context}"
                        }
                    }

                    div {
                        class: "error-actions",

                        div {
                            class: "error-suggestions",
                            "💡 Suggestions:",
                            ul {
                                for suggestion in error_suggestions(&error.error_type) {
                                    li { key: "{suggestion}", "{suggestion}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Imperative shell: trigger CSV export with platform-specific download.
fn export_error_report(errors: &[PipelineError]) {
    let csv_content = format_error_report_csv(errors);
    let filename = error_report_filename();

    if let Err(e) = crate::services::download_facade::download_csv(
        crate::services::download_facade::DownloadRequest {
            filename: &filename,
            content: &csv_content,
        },
    ) {
        tracing::error!("Failed to export error report: {}", e);
    } else {
        tracing::info!("Error report exported to: {}", filename);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ERROR_COUNT_WITH_ISSUES: usize = 2;

    #[test]
    fn error_panel_export_button_is_enabled_when_errors_exist() {
        let model = export_report_button_model(ERROR_COUNT_WITH_ISSUES);

        assert_eq!(model.label, EXPORT_REPORT_LABEL);
        assert_eq!(model.variant, ButtonVariant::Secondary);
        assert_eq!(model.scale, ButtonSize::Medium);
        assert!(!model.is_disabled);
        assert_eq!(model.testid, ERROR_PANEL_EXPORT_TEST_ID);
    }

    #[test]
    fn error_panel_export_button_is_disabled_without_errors() {
        let model = export_report_button_model(0);

        assert!(model.is_disabled);
        assert_eq!(model.testid, ERROR_PANEL_EXPORT_TEST_ID);
    }

    #[test]
    fn error_panel_close_button_preserves_primary_footer_action() {
        let model = footer_close_button_model();

        assert_eq!(model.label, CLOSE_PANEL_LABEL);
        assert_eq!(model.variant, ButtonVariant::Primary);
        assert_eq!(model.scale, ButtonSize::Medium);
        assert!(!model.is_disabled);
        assert_eq!(model.testid, ERROR_PANEL_FOOTER_CLOSE_TEST_ID);
    }

    #[test]
    fn error_panel_header_close_button_preserves_close_icon_action() {
        let model = header_close_button_model();

        assert_eq!(model.label, CLOSE_ICON_LABEL);
        assert_eq!(model.variant, ButtonVariant::Secondary);
        assert_eq!(model.scale, ButtonSize::Small);
        assert!(!model.is_disabled);
        assert_eq!(model.testid, ERROR_PANEL_HEADER_CLOSE_TEST_ID);
    }
}
