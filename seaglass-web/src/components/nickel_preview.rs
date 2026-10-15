//! Nickel source preview panel with syntax highlighting and editing.
//!
//! Subscribes to the pipeline state and renders the current pipeline
//! as highlighted Nickel source text. Supports toggling to edit mode
//! for direct Nickel editing with apply/cancel.
//!
//! Component purity: no platform I/O imports (clipboard and download
//! delegate to services).

use crate::commands::{execute_command, CommandHistory, StateChangeCommand};
use crate::models::DataChannel;
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;
use seaglass_ui_model::history::HistoryActionType;
use seaglass_viewmodel::display::nickel_highlight::highlight_nickel;

/// Nickel source preview panel — renders the current pipeline as `.ncl` text.
///
/// Supports preview mode (highlighted, read-only) and edit mode (textarea).
#[component]
pub fn NickelPreview() -> Element {
    let radio = use_radio::<Pipeline, DataChannel>(DataChannel::NodeUpdated);
    let cmd_radio = use_radio::<CommandHistory, DataChannel>(DataChannel::AppHistory);
    let (mut is_collapsed, copy_feedback) = (use_signal(|| true), use_signal(|| false));
    let (is_editing, edit_source) = (use_signal(|| false), use_signal(String::new));
    let edit_error = use_signal(|| None::<String>);

    // Cache Nickel serialization — only recompute when pipeline changes
    let nickel_source = use_memo(move || {
        let pipeline = radio.read().clone();
        match seaglass_pipeline_io::pipeline_format::pipeline_to_nickel_styled(&pipeline) {
            Ok(source) => source,
            Err(e) => format!("# Error serializing pipeline\n# {e}"),
        }
    });

    // Highlight the source for preview mode
    let highlighted_spans = use_memo(move || highlight_nickel(&nickel_source()));

    rsx! {
        div {
            class: "nickel-preview",
            "data-testid": "nickel-preview",

            div {
                class: "nickel-preview-header",
                onclick: move |_| is_collapsed.set(!is_collapsed()),
                span { class: "nickel-preview-toggle",
                    if is_collapsed() { "▶ " } else { "▼ " }
                    "{{ }} Nickel Source"
                }
            }

            // Collapsible content
            if !is_collapsed() {
                div {
                    class: "nickel-preview-content",

                    // Action buttons
                    if is_editing() {
                        NickelEditToolbar {
                            edit_source,
                            edit_error,
                            is_editing,
                            radio,
                            cmd_radio,
                        }
                    } else {
                        NickelPreviewToolbar {
                            nickel_source: nickel_source.clone(),
                            edit_source,
                            is_editing,
                            edit_error,
                            copy_feedback,
                        }
                    }

                    // Content area
                    if is_editing() {
                        NickelEditArea { edit_source, edit_error }
                    } else {
                        NickelHighlightedSource { nickel_source: nickel_source.clone(), highlighted_spans }
                    }
                }
            }
        }
    }
}

/// Textarea for direct Nickel editing.
#[component]
fn NickelEditArea(mut edit_source: Signal<String>, edit_error: Signal<Option<String>>) -> Element {
    rsx! {
        textarea {
            class: "nickel-edit-textarea",
            value: "{edit_source}",
            oninput: move |evt| edit_source.set(evt.value()),
        }
        if let Some(error) = edit_error() {
            div { class: "nickel-edit-error", "{error}" }
        }
    }
}

/// Highlighted Nickel source with line numbers.
#[component]
fn NickelHighlightedSource(
    nickel_source: Memo<String>,
    highlighted_spans: Memo<Vec<seaglass_viewmodel::display::nickel_highlight::HighlightSpan>>,
) -> Element {
    rsx! {
        div {
            class: "nickel-preview-source",
            pre { class: "nickel-line-numbers", {line_numbers(&nickel_source())} }
            pre {
                class: "nickel-code",
                code {
                    for (idx, span) in highlighted_spans().iter().enumerate() {
                        span { key: "{idx}", class: "{span.kind.css_class()}", "{span.text}" }
                    }
                }
            }
        }
    }
}

/// Toolbar shown during Nickel editing (Apply + Cancel).
#[component]
fn NickelEditToolbar(
    edit_source: Signal<String>,
    mut edit_error: Signal<Option<String>>,
    mut is_editing: Signal<bool>,
    mut radio: Radio<Pipeline, DataChannel>,
    mut cmd_radio: Radio<CommandHistory, DataChannel>,
) -> Element {
    rsx! {
        div {
            class: "nickel-preview-actions",
            button {
                class: "btn btn-sm btn-primary",
                onclick: move |_| {
                    let source = edit_source();
                    match crate::services::nickel_edit_service::apply_nickel_source(&source) {
                        Ok(new_pipeline) => {
                            let (original_df, file_loaded) = {
                                let current = radio.read();
                                (current.original_df.clone(), current.file_loaded)
                            };
                            let command = Box::new(StateChangeCommand::new_at(
                                "Apply Nickel edit".to_string(),
                                HistoryActionType::PipelineImported,
                                None,
                                crate::time::command_timestamp(),
                                move |pipeline| {
                                    *pipeline = seaglass_viewmodel::display::state_construction::merge_imported_pipeline(
                                        new_pipeline, original_df, file_loaded,
                                    );
                                },
                            ));
                            if let Err(e) = execute_command(command, &mut radio, &mut cmd_radio) {
                                edit_error.set(Some(format!("Error applying: {e}")));
                            } else {
                                crate::services::state::history::save(&radio, &cmd_radio);
                                is_editing.set(false);
                                edit_error.set(None);
                            }
                        }
                        Err(e) => edit_error.set(Some(e.to_string())),
                    }
                },
                "✓ Apply"
            }
            button {
                class: "btn btn-sm btn-secondary",
                onclick: move |_| { is_editing.set(false); edit_error.set(None); },
                "✕ Cancel"
            }
        }
    }
}

/// Toolbar shown in preview mode (Edit + Copy + Download).
#[component]
fn NickelPreviewToolbar(
    nickel_source: Memo<String>,
    mut edit_source: Signal<String>,
    mut is_editing: Signal<bool>,
    mut edit_error: Signal<Option<String>>,
    mut copy_feedback: Signal<bool>,
) -> Element {
    rsx! {
        div {
            class: "nickel-preview-actions",
            button {
                class: "btn btn-sm btn-secondary",
                onclick: {
                    let source = nickel_source.clone();
                    move |_| { edit_source.set(source()); is_editing.set(true); edit_error.set(None); }
                },
                "✎ Edit"
            }
            button {
                class: "btn btn-sm btn-secondary",
                onclick: {
                    let source = nickel_source.clone();
                    move |_| {
                        let is_copied = crate::services::clipboard_service::copy_to_clipboard(&source());
                        copy_feedback.set(is_copied);
                    }
                },
                if copy_feedback() { "✓ Copied" } else { "📋 Copy" }
            }
            button {
                class: "btn btn-sm btn-secondary",
                onclick: {
                    let source = nickel_source.clone();
                    move |_| {
                        if let Err(e) = crate::services::download_facade::download_nickel(
                            crate::services::download_facade::DownloadRequest {
                                filename: "pipeline.ncl",
                                content: &source(),
                            },
                        ) {
                            tracing::error!("Failed to download Nickel file: {e}");
                        }
                    }
                },
                "💾 Download .ncl"
            }
        }
    }
}

/// Generate line number text for the gutter.
fn line_numbers(source: &str) -> String {
    let count = source.lines().count().max(1);
    (1..=count)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}
