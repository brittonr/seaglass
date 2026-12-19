//! Export menu shell for validation display downloads.

use dioxus::prelude::*;
use seaglass_platform_core::download::payload::Exported;

const RULE_FORMAT_COUNT: usize = 2;

#[component]
pub(super) fn Menu(
    mut show_menu: Signal<bool>,
    result: super::model::ResultData,
    pipeline_name: Option<String>,
    operation_context: Option<String>,
) -> Element {
    rsx! {
        div { class: "validation-export-controls relative",
            button {
                class: "btn btn-secondary btn-sm flex items-center gap-xs",
                onclick: move |_| { show_menu.set(!show_menu()); },
                "📊 Export"
                if show_menu() { " ▼" } else { " ▶" }
            }
            if show_menu() {
                Dropdown {
                    show_menu,
                    result: result.clone(),
                    pipeline_name: pipeline_name.clone(),
                    operation_context: operation_context.clone(),
                }
            }
        }
    }
}

#[component]
fn Dropdown(
    mut show_menu: Signal<bool>,
    result: super::model::ResultData,
    pipeline_name: Option<String>,
    operation_context: Option<String>,
) -> Element {
    rsx! {
        div { class: "export-menu absolute top-0 right-0 bg-secondary card p-sm z-50 shadow-retro-lg",
            div { class: "text-xs text-secondary mb-sm font-medium", "Export Format:" }

            for format in seaglass_validation_viewmodel::validation_service_types::ValidationExportService::available_formats() {
                button {
                    key: "{format.file_extension()}",
                    class: "btn btn-text btn-full-width text-left",
                    onclick: {
                        let result_snapshot = result.clone();
                        let pipeline_label = pipeline_name.clone();
                        let context_label = operation_context.clone();
                        move |_| {
                            match download_result(format, &result_snapshot, pipeline_label.clone(), context_label.clone()) {
                                Ok(result) => tracing::info!(
                                    "Export successful: {} (CSV formula policy: {:?})",
                                    result.content, result.csv_formula_policy
                                ),
                                Err(error) => tracing::error!("{error}"),
                            }
                            show_menu.set(false);
                        }
                    },
                    "{icon(format)} {format}"
                }
            }

            div { class: "border-t border-secondary my-sm" }
            div { class: "text-xs text-secondary mb-sm font-medium", "Export as Rules:" }

            for (label, rule_format) in rule_formats() {
                button {
                    key: "{label}",
                    class: "btn btn-text btn-full-width text-left",
                    onclick: {
                        let result_snapshot = result.clone();
                        let pipeline_label = pipeline_name.clone();
                        move |_| {
                            match download_rules(&result_snapshot, pipeline_label.clone(), rule_format) {
                                Ok((count, filename)) => tracing::info!("Exported {count} validation rules to {filename}"),
                                Err(error) => tracing::error!("{error}"),
                            }
                            show_menu.set(false);
                        }
                    },
                    "{label}"
                }
            }
        }
    }
}

fn rule_formats() -> [(
    &'static str,
    seaglass_validation_viewmodel::validation_export_logic::RuleExportFormat,
); RULE_FORMAT_COUNT] {
    [
        (
            "📋 JSON Rules",
            seaglass_validation_viewmodel::validation_export_logic::RuleExportFormat::Json,
        ),
        (
            "⚙️ Nickel Rules",
            seaglass_validation_viewmodel::validation_export_logic::RuleExportFormat::Nickel,
        ),
    ]
}

fn download_result(
    format: seaglass_validation_viewmodel::validation_service_types::ValidationExportFormat,
    result: &super::model::ResultData,
    pipeline_name: Option<String>,
    operation_context: Option<String>,
) -> Result<Exported<String>, String> {
    let (content, filename) =
        seaglass_validation_viewmodel::validation_export_logic::build_validation_export(
            result,
            format,
            pipeline_name,
            operation_context,
            crate::time::command_timestamp(),
        )?;
    crate::services::download_facade::download_text(
        crate::services::download_facade::DownloadRequest {
            filename: &filename,
            content: &content.content,
        },
    )
    .map_err(|error| format!("Export failed: {error}"))?;
    Ok(Exported {
        content: filename,
        csv_formula_policy: content.csv_formula_policy,
    })
}

fn download_rules(
    result: &super::model::ResultData,
    pipeline_name: Option<String>,
    format: seaglass_validation_viewmodel::validation_export_logic::RuleExportFormat,
) -> Result<(u64, String), String> {
    let (count, content, filename) =
        seaglass_validation_viewmodel::validation_export_logic::build_rules_export(
            result,
            pipeline_name,
            format,
            crate::time::command_timestamp(),
        )?;
    crate::services::download_facade::download_text(
        crate::services::download_facade::DownloadRequest {
            filename: &filename,
            content: &content,
        },
    )
    .map_err(|error| format!("Rule export failed: {error}"))?;
    Ok((count, filename))
}

fn icon(
    format: seaglass_validation_viewmodel::validation_service_types::ValidationExportFormat,
) -> &'static str {
    seaglass_validation_viewmodel::validation_export_logic::export_format_icon(format)
}
