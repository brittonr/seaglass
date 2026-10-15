// src/components/file_picker.rs
use crate::commands::CommandHistory;
use crate::models::DataChannel;
use crate::services::file_operations::CsvProcessingConfig;
use dioxus::html::FileData;
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;
use tracing::{info, warn};

struct UploadedFileArgs {
    file_data: FileData,
    file_content: Signal<String>,
    error_message: Signal<Option<String>>,
    selected_filename: Signal<Option<String>>,
    processing: Signal<bool>,
    mode: Signal<String>,
    custom: Signal<String>,
    override_header_detection: Signal<bool>,
    override_type_inference: Signal<bool>,
    null_values_input: Signal<String>,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history: Radio<CommandHistory, DataChannel>,
}

struct CsvConfigInput<'a> {
    mode: &'a str,
    custom: &'a str,
    override_header_detection: bool,
    override_type_inference: bool,
    nulls: Vec<String>,
}

/// Pure: build CSV processing config from UI state values
fn build_csv_processing_config(input: CsvConfigInput<'_>) -> CsvProcessingConfig {
    use crate::services::file_operations::csv_config::DelimiterMode;

    debug_assert!(!input.mode.contains('\0'));
    debug_assert!(!input.custom.contains('\0'));

    CsvProcessingConfig {
        delimiter_mode: match input.mode {
            "auto" => DelimiterMode::Auto,
            "comma" => DelimiterMode::Comma,
            "tab" => DelimiterMode::Tab,
            "semicolon" => DelimiterMode::Semicolon,
            "pipe" => DelimiterMode::Pipe,
            "custom" => DelimiterMode::Custom,
            _ => DelimiterMode::Auto,
        },
        custom_delimiter: if input.custom.is_empty() {
            None
        } else {
            Some(input.custom.to_string())
        },
        override_header_detection: Some(input.override_header_detection),
        override_type_inference: Some(input.override_type_inference),
        null_values: input.nulls,
        separator_byte: b',',
        has_header: true,
        quote_char: Some(b'"'),
        skip_rows: 0,
        max_rows: None,
        encoding: "utf-8".to_string(),
        comment_char: None,
        infer_schema_rows: Some(1000),
    }
}

/// Async handler: read file content, build config, load into pipeline.
async fn process_uploaded_file(args: UploadedFileArgs) {
    let UploadedFileArgs {
        file_data,
        mut file_content,
        mut error_message,
        mut selected_filename,
        mut processing,
        mode,
        custom,
        override_header_detection,
        override_type_inference,
        null_values_input,
        mut global_radio,
        mut command_history,
    } = args;
    debug_assert!(null_values_input().len() <= null_values_input().capacity());
    debug_assert!(mode().len() <= mode().capacity());
    let file_name = file_data.name();
    info!("File upload started: {}", file_name);
    selected_filename.set(Some(file_name.clone()));

    match file_data.read_string().await {
        Ok(content) => {
            file_content.set(content.clone());
            let null_values =
                seaglass_viewmodel::display::table_logic::parse_null_values(&null_values_input());
            let config = build_csv_processing_config(CsvConfigInput {
                mode: &mode(),
                custom: &custom(),
                override_header_detection: override_header_detection(),
                override_type_inference: override_type_inference(),
                nulls: null_values,
            });
            match crate::services::file_import_service::process_and_load_file(
                crate::services::file_import_service::FileLoadRequest {
                    file_name: &file_name,
                    content: &content,
                    config: &config,
                },
                &mut global_radio,
                &mut command_history,
            ) {
                Ok(()) => error_message.set(None),
                Err(e) => {
                    error_message.set(Some(e.clone()));
                    warn!("{}", e);
                }
            }
        }
        Err(e) => {
            error_message.set(Some(format!("Failed to read file content: {e}")));
            warn!("Failed to read file content: {}", e);
        }
    }
    processing.set(false);
}

#[component]
pub fn FilePicker(
    global_radio: Radio<Pipeline, DataChannel>,
    command_history: Radio<CommandHistory, DataChannel>,
) -> Element {
    let file_content = use_signal(String::new);
    let error_message = use_signal(|| None::<String>);
    let selected_filename = use_signal(|| None::<String>);
    let mut processing = use_signal(|| false);
    let mode = use_signal(|| "auto".to_string());
    let custom = use_signal(String::new);
    let mut show_advanced_options = use_signal(|| false);
    let override_header_detection = use_signal(|| false);
    let override_type_inference = use_signal(|| false);
    let null_values_input = use_signal(|| "NULL,null,N/A,n/a,NA,None,#N/A".to_string());

    let on_file_change = move |evt: Event<FormData>| {
        if let Some(file_data) = evt.files().first().cloned() {
            processing.set(true);
            spawn(process_uploaded_file(UploadedFileArgs {
                file_data,
                file_content,
                error_message,
                selected_filename,
                processing,
                mode,
                custom,
                override_header_detection,
                override_type_inference,
                null_values_input,
                global_radio,
                command_history,
            }));
        }
    };

    rsx! {
        div {
            class: "file-picker-node",
            "data-testid": "file-picker",
            div { class: "form-group",
                input {
                    r#type: "file", accept: ".csv,.xlsx,.parquet,.json,.xml",
                    "data-testid": "file-picker-input",
                    onchange: on_file_change, disabled: processing(),
                    class: "form-group",
                }
            }
            div { class: "form-group",
                button {
                    class: "btn btn-sm",
                    onclick: move |_| show_advanced_options.set(!show_advanced_options()),
                    if show_advanced_options() { "\u{25bc} CSV Options" }
                    else { "\u{25b6} CSV Options" }
                }
            }
            if show_advanced_options() {
                AdvancedCsvOptions { null_values_input, override_type_inference }
            }
            FilePickerStatus {
                is_processing: processing(),
                error_message: error_message(),
                selected_filename: selected_filename(),
            }
        }
    }
}

// ============================================================================
// Sub-components
// ============================================================================

/// Advanced CSV import options panel.
#[component]
fn AdvancedCsvOptions(
    null_values_input: Signal<String>,
    override_type_inference: Signal<bool>,
) -> Element {
    let mut nvi = null_values_input;
    let mut oti = override_type_inference;

    rsx! {
        div { class: "advanced-options panel-elevated mt-sm",
            div { class: "form-group",
                label { r#for: "null-values", "Null Value Patterns (comma-separated):" }
                input {
                    id: "null-values", r#type: "text", class: "form-control",
                    value: "{nvi()}", oninput: move |evt| nvi.set(evt.value()),
                    placeholder: "NULL,null,N/A,n/a,NA,None,#N/A",
                    title: "Enter comma-separated values that should be treated as null/missing data",
                }
                small { class: "form-text text-muted",
                    "Values that should be treated as missing data. Empty cells are always included automatically."
                }
            }
            NullValuePresets { nvi }
            div { class: "form-group mt-md",
                label { class: "form-check-label",
                    input { r#type: "checkbox", class: "form-check-input mr-sm",
                        checked: oti(), onchange: move |evt| oti.set(evt.checked()),
                    }
                    "Enable automatic type inference"
                }
                small { class: "form-text text-muted block mt-xs",
                    "\u{26a0}\u{fe0f} Warning: May fail with mixed date formats. Disable if you get date parsing errors."
                }
            }
        }
    }
}

/// Quick preset buttons for null value patterns
#[component]
fn NullValuePresets(mut nvi: Signal<String>) -> Element {
    let preset = |label: &str, values: &str| {
        let v = values.to_string();
        let cls = if values.is_empty() {
            "btn btn-sm btn-outline-secondary"
        } else {
            "btn btn-sm btn-outline-primary"
        };
        rsx! { button { class: cls, onclick: move |_| nvi.set(v.clone()), "{label}" } }
    };
    rsx! {
        div { class: "form-group mt-sm",
            label { "Quick presets:" }
            div { class: "flex gap-sm flex-wrap",
                {preset("Standard", "NULL,null,N/A,n/a,NA,None,#N/A")}
                {preset("SQL Only", "NULL,null")}
                {preset("R/Python", "NA,NaN,N/A,<NA>")}
                {preset("Excel Errors", "#N/A,#NULL!,#NUM!,#DIV/0!,#VALUE!,#REF!,#NAME?")}
                {preset("Clear", "")}
            }
        }
    }
}

/// File picker status display (processing, error, success).
#[component]
fn FilePickerStatus(
    is_processing: bool,
    error_message: Option<String>,
    selected_filename: Option<String>,
) -> Element {
    if is_processing {
        rsx! { div { class: "text-info", "⏳ Processing..." } }
    } else if let Some(error) = &error_message {
        rsx! { div { class: "text-error", "❌ {error}" } }
    } else if let Some(filename) = &selected_filename {
        rsx! { div { class: "text-success", "✅ {filename}" } }
    } else {
        rsx! {}
    }
}
