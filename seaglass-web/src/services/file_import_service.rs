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
#[cfg(target_arch = "wasm32")]
use crate::services::browser_file_import::{
    read_browser_file_input, BrowserFileInputRequest, BrowserFilePayload,
};
use crate::services::file_operations::CsvProcessingConfig;
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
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
    debug_assert!(!request.file_name.is_empty());
    debug_assert!(!request.config.encoding.is_empty());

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
