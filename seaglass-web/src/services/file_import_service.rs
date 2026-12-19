//! Imperative shell: file import orchestration.
//!
//! Handles the flow of processing file content and loading it into the
//! pipeline via commands. Components call this instead of inlining the
//! full import flow.
//!
//! Pipeline format detection delegates to `PipelineFormat::from_extension`
//! so format support stays in sync with CLI automatically.

use crate::commands::file_commands::LoadFileCommand;
use crate::commands::CommandHistory;
use crate::models::DataChannel;
use crate::services::browser_file_import::{
    browser_import_size_error, parse_granted_tabular_bytes, BrowserTabularMapping,
    DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES,
};
#[cfg(target_arch = "wasm32")]
use crate::services::browser_file_import::{
    read_browser_file_input, BrowserFileInputRequest, BrowserFilePayload,
};
use crate::services::file_operations::CsvProcessingConfig;
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_data_io::file_formats::{ensure_tabular_path_supported, FileFormat};
use seaglass_dataframe_model::shared_df::{IntoSharedDataFrame, SharedDataFrame};
use seaglass_types::pipeline::Pipeline;
use seaglass_viewmodel::file_import::{materialize_file_load_intent, FileImportFacts};
use tracing::info;

const FILE_PROCESSING_ERROR_PREFIX: &str = "File processing error";
const FILE_LOAD_ERROR_PREFIX: &str = "Failed to load file";

/// Process file content and load it into the pipeline.
///
/// Orchestrates: file processing (functional core) → command execution (imperative shell).
pub struct FileLoadRequest<'a> {
    pub file_name: &'a str,
    pub content: &'a str,
    pub config: &'a CsvProcessingConfig,
}

pub fn process_and_load_file(
    request: FileLoadRequest<'_>,
    global_radio: &mut Radio<Pipeline, DataChannel>,
    command_history: &mut Radio<CommandHistory, DataChannel>,
) -> Result<(), String> {
    debug_assert_ne!(request.file_name.len(), 0);
    debug_assert_ne!(request.config.encoding.len(), 0);

    let intent = materialize_file_load_intent(FileImportFacts {
        file_name: request.file_name,
        content: request.content,
        config: request.config,
    })
    .map_err(|e| format!("{FILE_PROCESSING_ERROR_PREFIX}: {e}"))?;

    let row_count = intent.metadata.row_count;
    let column_count = intent.metadata.column_count;

    info!(
        "Processed {}: {} rows, {} columns",
        request.file_name, row_count, column_count
    );

    let command = LoadFileCommand::new_at(
        intent.file_name,
        intent.dataframe,
        crate::time::command_timestamp(),
    );

    crate::commands::execute_command(Box::new(command), global_radio, command_history)
        .map_err(|e| format!("{FILE_LOAD_ERROR_PREFIX}: {e}"))?;

    info!("File loaded successfully: {}", request.file_name);

    Ok(())
}

/// Command-ready browser file bytes. The browser grants the bytes, not a host path.
pub struct GrantedFileLoadRequest<'a> {
    pub file_name: &'a str,
    pub bytes: &'a [u8],
    pub csv_config: &'a CsvProcessingConfig,
    pub mapping: BrowserTabularMapping<'a>,
}

/// Preserve CSV UI options; route other tabular formats to the browser byte
/// parser. This boundary has no host path access.
fn materialize_granted_frame(
    request: &GrantedFileLoadRequest<'_>,
) -> Result<SharedDataFrame, String> {
    if request.bytes.len() as u64 > DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES {
        return Err(browser_import_size_error(
            request.file_name,
            request.bytes.len() as f64,
            DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES,
        ));
    }
    ensure_tabular_path_supported(request.file_name).map_err(|error| error.to_string())?;
    let format = FileFormat::from_filename(request.file_name).map_err(|error| error.to_string())?;
    if format == FileFormat::Csv {
        let content = std::str::from_utf8(request.bytes)
            .map_err(|error| format!("{FILE_PROCESSING_ERROR_PREFIX}: {error}"))?;
        let intent = materialize_file_load_intent(FileImportFacts {
            file_name: request.file_name,
            content,
            config: request.csv_config,
        })
        .map_err(|error| format!("{FILE_PROCESSING_ERROR_PREFIX}: {error}"))?;
        return Ok(intent.dataframe);
    }
    parse_granted_tabular_bytes(request.file_name, request.bytes, request.mapping)
        .map(IntoSharedDataFrame::into_shared)
        .map_err(|error| format!("{FILE_PROCESSING_ERROR_PREFIX}: {error}"))
}

/// Reject oversized payloads before parsing and dispatch the resulting
/// DataFrame through the same history-recording command as CSV imports.
pub fn process_and_load_granted_bytes(
    request: GrantedFileLoadRequest<'_>,
    global_radio: &mut Radio<Pipeline, DataChannel>,
    command_history: &mut Radio<CommandHistory, DataChannel>,
) -> Result<(), String> {
    let dataframe = materialize_granted_frame(&request)?;
    info!(
        "Processed {}: {} rows, {} columns",
        request.file_name,
        dataframe.height(),
        dataframe.width()
    );
    let command = LoadFileCommand::new_at(
        request.file_name.to_string(),
        dataframe,
        crate::time::command_timestamp(),
    );
    crate::commands::execute_command(Box::new(command), global_radio, command_history)
        .map_err(|error| format!("{FILE_LOAD_ERROR_PREFIX}: {error}"))?;
    info!("File loaded successfully: {}", request.file_name);
    Ok(())
}

#[cfg(target_arch = "wasm32")]
const OPEN_PIPELINE_INPUT_ID: &str = "open-pipeline-input";
#[cfg(target_arch = "wasm32")]
const UNEXPECTED_BROWSER_PIPELINE_PAYLOAD: &str =
    "Unexpected browser import payload for pipeline import";

#[cfg(target_arch = "wasm32")]
fn handle_pipeline_file_import_wasm(
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
    import_status: Signal<String>,
) {
    let mut failure_status = import_status;

    read_browser_file_input(
        BrowserFileInputRequest::pipeline(OPEN_PIPELINE_INPUT_ID),
        move |payload| {
            dispatch_pipeline_import_payload(
                payload,
                global_radio,
                command_history_radio,
                import_status,
            );
        },
        move |error| {
            let message = error.to_string();
            tracing::error!("{message}");
            failure_status.set(message);
        },
    );
}

#[cfg(target_arch = "wasm32")]
fn dispatch_pipeline_import_payload(
    payload: BrowserFilePayload,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
    mut import_status: Signal<String>,
) {
    match payload {
        BrowserFilePayload::PipelineBinary { bytes, format, .. } => {
            crate::services::state::import::bytes(
                &bytes,
                format,
                global_radio,
                command_history_radio,
                import_status,
            );
        }
        BrowserFilePayload::PipelineText { text, format, .. } => {
            crate::services::state::import::text(
                &text,
                format,
                global_radio,
                command_history_radio,
                import_status,
            );
        }
        BrowserFilePayload::TextFile { .. } => {
            tracing::error!("{UNEXPECTED_BROWSER_PIPELINE_PAYLOAD}");
            import_status.set(UNEXPECTED_BROWSER_PIPELINE_PAYLOAD.to_string());
        }
    }
}

/// Handle a pipeline file import from a file input event.
///
/// Imperative shell: delegates DOM/FileReader work and pure metadata
/// classification to the shared browser import port, then dispatches the typed
/// payload to the appropriate pipeline import function.
#[cfg_attr(not(target_arch = "wasm32"), allow(unused_variables))]
pub fn handle_pipeline_file_import(
    evt: Event<FormData>,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
    import_status: Signal<String>,
) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = evt;
        handle_pipeline_file_import_wasm(global_radio, command_history_radio, import_status);
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = evt;
        tracing::warn!("Pipeline file import is only supported in WASM");
    }
}

#[cfg(test)]
mod granted_file_tests {
    use super::*;
    use seaglass_data_io::services::file_operations::csv_config::DelimiterMode;
    use std::collections::BTreeMap;

    #[test]
    fn csv_bytes_obey_custom_delimiter_and_header_options() {
        let mut config = CsvProcessingConfig::default();
        config.delimiter_mode = DelimiterMode::Custom;
        config.custom_delimiter = Some("|".to_string());
        let frame = materialize_granted_frame(&GrantedFileLoadRequest {
            file_name: "granted.csv",
            bytes: b"name|score\nAda|8\n",
            csv_config: &config,
            mapping: BrowserTabularMapping::default(),
        })
        .expect("CSV import should apply the selected delimiter");
        assert_eq!(frame.height(), 1);
        assert_eq!(
            frame.column("name").unwrap().str().unwrap().get(0),
            Some("Ada")
        );
        assert_eq!(frame.width(), 2);
    }

    #[test]
    fn nested_json_bytes_use_selected_row_and_column_paths() {
        let config = CsvProcessingConfig::default();
        let columns = BTreeMap::from([("name".to_string(), "/person/name".to_string())]);
        let frame = materialize_granted_frame(&GrantedFileLoadRequest {
            file_name: "granted.json",
            bytes: br#"{"data":[{"person":{"name":"Ada"}}]}"#,
            csv_config: &config,
            mapping: BrowserTabularMapping {
                json_row_pointer: Some("/data"),
                json_column_paths: Some(&columns),
                ..BrowserTabularMapping::default()
            },
        })
        .expect("granted JSON mapping should select nested rows");
        assert_eq!(frame.height(), 1);
        assert_eq!(
            frame.column("name").unwrap().str().unwrap().get(0),
            Some("Ada")
        );
    }

    #[test]
    fn unsupported_parquet_does_not_load_as_csv_or_json() {
        let config = CsvProcessingConfig::default();
        let error = materialize_granted_frame(&GrantedFileLoadRequest {
            file_name: "granted.parquet",
            bytes: b"not-parquet",
            csv_config: &config,
            mapping: BrowserTabularMapping::default(),
        })
        .expect_err("browser Parquet requires an explicit supported byte parser");
        assert!(error.contains("Parquet"));
    }
}
