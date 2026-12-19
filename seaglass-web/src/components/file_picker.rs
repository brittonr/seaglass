// src/components/file_picker.rs
use crate::commands::CommandHistory;
use crate::models::DataChannel;
use crate::services::browser_file_import::{
    browser_import_size_error, BrowserTabularMapping, DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES,
};
use crate::services::file_operations::CsvProcessingConfig;
use dioxus::html::FileData;
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;
use tracing::{info, warn};
use std::collections::BTreeMap;

struct UploadedFileArgs {
    file_data: FileData,
    error_message: Signal<Option<String>>,
    selected_filename: Signal<Option<String>>,
    processing: Signal<bool>,
    mode: Signal<String>,
    custom: Signal<String>,
    override_header_detection: Signal<bool>,
    override_type_inference: Signal<bool>,
    null_values_input: Signal<String>,
    json_row_pointer: Signal<String>,
    json_column_paths: Signal<String>,
    xml_row_path: Signal<String>,
    xml_column_paths: Signal<String>,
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

/// One `column=selector` per line. Keep the selectors explicit: the byte
/// parser rejects a row selector without columns (and vice versa).
fn parse_column_paths(input: &str) -> Result<Option<BTreeMap<String, String>>, String> {
    if input.trim().is_empty() {
        return Ok(None);
    }
    let mut paths = BTreeMap::new();
    for line in input.lines() {
        let (name, selector) = line
            .split_once('=')
            .ok_or_else(|| format!("Invalid column selector '{line}': expected column=selector"))?;
        let (name, selector) = (name.trim(), selector.trim());
        if name.is_empty() || selector.is_empty() {
            return Err(format!("Invalid column selector '{line}': column and selector are required"));
        }
        if paths.insert(name.to_string(), selector.to_string()).is_some() {
            return Err(format!("Duplicate column selector: {name}"));
        }
    }
    Ok(Some(paths))
}

fn configured_selector(selector: &str) -> Option<&str> {
    let selector = selector.trim();
    (!selector.is_empty()).then_some(selector)
}

fn check_granted_file_size(file_name: &str, size: u64) -> Result<(), String> {
    if size > DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES {
        return Err(browser_import_size_error(
            file_name,
            size as f64,
            DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES,
        ));
    }
    Ok(())
}

/// Async handler: read bounded user-granted bytes, build CSV options, load via command history.
async fn process_uploaded_file(args: UploadedFileArgs) {
    let UploadedFileArgs {
        file_data,
        error_message,
        selected_filename,
        processing,
        mode,
        custom,
        override_header_detection,
        override_type_inference,
        null_values_input,
        json_row_pointer,
        json_column_paths,
        xml_row_path,
        xml_column_paths,
        mut global_radio,
        mut command_history,
    } = args;
    let mut error_message = error_message;
    let mut selected_filename = selected_filename;
    let mut processing = processing;
    let file_name = file_data.name();
    info!("File upload started: {}", file_name);
    selected_filename.set(Some(file_name.clone()));
    let result = async {
        // Dioxus FileData holds the user's browser File. Reject its reported
        // size before read_bytes allocates; check the actual length as well.
        check_granted_file_size(&file_name, file_data.size())?;
        let bytes = file_data
            .read_bytes()
            .await
            .map_err(|error| format!("Failed to read file content: {error}"))?;
        check_granted_file_size(&file_name, bytes.len() as u64)?;
        let config = build_csv_processing_config(CsvConfigInput {
            mode: &mode(),
            custom: &custom(),
            override_header_detection: override_header_detection(),
            override_type_inference: override_type_inference(),
            nulls: seaglass_viewmodel::display::table_logic::parse_null_values(
                &null_values_input(),
            ),
        });
        let is_json = file_name.to_ascii_lowercase().ends_with(".json");
        let is_xml = file_name.to_ascii_lowercase().ends_with(".xml");
        let json_columns = if is_json {
            parse_column_paths(&json_column_paths())?
        } else {
            None
        };
        let xml_columns = if is_xml {
            parse_column_paths(&xml_column_paths())?
        } else {
            None
        };
        let json_row = json_row_pointer();
        let xml_row = xml_row_path();
        crate::services::file_import_service::process_and_load_granted_bytes(
            crate::services::file_import_service::GrantedFileLoadRequest {
                file_name: &file_name,
                bytes: &bytes,
                csv_config: &config,
                mapping: BrowserTabularMapping {
                    json_row_pointer: if is_json { configured_selector(&json_row) } else { None },
                    json_column_paths: json_columns.as_ref(),
                    xml_row_path: if is_xml { configured_selector(&xml_row) } else { None },
                    xml_column_paths: xml_columns.as_ref(),
                },
            },
            &mut global_radio,
            &mut command_history,
        )
    }
    .await;
    if let Err(error) = result {
        warn!("{}", error);
        error_message.set(Some(error));
    } else {
        error_message.set(None);
    }
    processing.set(false);
}

#[component]
pub fn FilePicker(
    global_radio: Radio<Pipeline, DataChannel>,
    command_history: Radio<CommandHistory, DataChannel>,
) -> Element {
    let error_message = use_signal(|| None::<String>);
    let selected_filename = use_signal(|| None::<String>);
    let mut processing = use_signal(|| false);
    let mode = use_signal(|| "auto".to_string());
    let custom = use_signal(String::new);
    let mut show_advanced_options = use_signal(|| false);
    let override_header_detection = use_signal(|| false);
    let override_type_inference = use_signal(|| false);
    let null_values_input = use_signal(|| "NULL,null,N/A,n/a,NA,None,#N/A".to_string());
    let json_row_pointer = use_signal(String::new);
    let json_column_paths = use_signal(String::new);
    let xml_row_path = use_signal(String::new);
    let xml_column_paths = use_signal(String::new);

    let on_file_change = move |evt: Event<FormData>| {
        if let Some(file_data) = evt.files().first().cloned() {
            let mut error_message = error_message;
            error_message.set(None);
            processing.set(true);
            spawn(process_uploaded_file(UploadedFileArgs {
                file_data,
                error_message,
                selected_filename,
                processing,
                mode,
                custom,
                override_header_detection,
                override_type_inference,
                null_values_input,
                json_row_pointer,
                json_column_paths,
                xml_row_path,
                xml_column_paths,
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
                    r#type: "file", accept: ".csv,.json,.jsonl,.ndjson,.xml,.xls,.xlsx",
                    "data-testid": "file-picker-input",
                    onchange: on_file_change, disabled: processing(),
                    class: "form-group",
                }
            }
            div { class: "form-group",
                button {
                    class: "btn btn-sm",
                    onclick: move |_| show_advanced_options.set(!show_advanced_options()),
                    if show_advanced_options() { "\u{25bc} Import Options" }
                    else { "\u{25b6} Import Options" }
                }
            }
            if show_advanced_options() {
                AdvancedCsvOptions { null_values_input, override_type_inference }
                TabularSelectorOptions {
                    json_row_pointer, json_column_paths, xml_row_path, xml_column_paths
                }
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

/// Explicit selectors for nested JSON and XML. Empty inputs use the strict
/// default flat-document readers instead of guessing a nested table.
#[component]
fn TabularSelectorOptions(
    json_row_pointer: Signal<String>,
    json_column_paths: Signal<String>,
    xml_row_path: Signal<String>,
    xml_column_paths: Signal<String>,
) -> Element {
    let mut json_row_pointer = json_row_pointer;
    let mut json_column_paths = json_column_paths;
    let mut xml_row_path = xml_row_path;
    let mut xml_column_paths = xml_column_paths;
    rsx! {
        div { class: "advanced-options panel-elevated mt-sm",
            div { class: "form-group",
                label { r#for: "json-row-pointer", "JSON row pointer (optional):" }
                input {
                    id: "json-row-pointer", r#type: "text", class: "form-control",
                    value: "{json_row_pointer()}",
                    oninput: move |evt| json_row_pointer.set(evt.value()),
                    placeholder: "/records",
                }
                label { r#for: "json-column-paths", "JSON columns (one column=pointer per line):" }
                textarea {
                    id: "json-column-paths", class: "form-control",
                    value: "{json_column_paths()}",
                    oninput: move |evt| json_column_paths.set(evt.value()),
                    placeholder: "name=/person/name",
                }
            }
            div { class: "form-group",
                label { r#for: "xml-row-path", "XML row path (optional):" }
                input {
                    id: "xml-row-path", r#type: "text", class: "form-control",
                    value: "{xml_row_path()}",
                    oninput: move |evt| xml_row_path.set(evt.value()),
                    placeholder: "/root/record",
                }
                label { r#for: "xml-column-paths", "XML columns (one column=direct-child element per line):" }
                textarea {
                    id: "xml-column-paths", class: "form-control",
                    value: "{xml_column_paths()}",
                    oninput: move |evt| xml_column_paths.set(evt.value()),
                    placeholder: "name=person",
                }
            }
        }
    }
}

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
        rsx! { div { class: "text-info", "data-testid": "file-picker-processing", "⏳ Processing..." } }
    } else if let Some(error) = &error_message {
        rsx! { div { class: "text-error", "data-testid": "file-picker-error", "❌ {error}" } }
    } else if let Some(filename) = &selected_filename {
        rsx! { div { class: "text-success", "data-testid": "file-picker-success", "✅ {filename}" } }
    } else {
        rsx! {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_file_size_rejects_over_budget_before_read() {
        assert!(check_granted_file_size(
            "large.csv",
            DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES
        )
        .is_ok());
        let error = check_granted_file_size(
            "large.xls",
            DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES + 1,
        )
        .unwrap_err();
        assert!(error.contains("large.xls"));
        assert!(error.contains("too large"));
    }

    #[test]
    fn column_selectors_accept_explicit_paths_and_reject_duplicates() {
        let paths = parse_column_paths("name=/person/name\nage=/age")
            .unwrap()
            .unwrap();
        assert_eq!(paths.get("name").map(String::as_str), Some("/person/name"));
        assert_eq!(paths.get("age").map(String::as_str), Some("/age"));
        assert!(parse_column_paths("name=/a\nname=/b").is_err());
        assert!(parse_column_paths("name=").is_err());
        assert!(parse_column_paths("name").is_err());
    }
}
