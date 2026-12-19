//! Pipeline import state shell helpers.

use dioxus::prelude::WritableExt;
use seaglass_viewmodel::transformation_shell::{
    contract_validation_warnings, prepare_import_validation,
};

pub fn text(
    content: &str,
    format: seaglass_pipeline_io::pipeline_format::PipelineFormat,
    mut global_radio: dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    mut command_history_radio: dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
    mut import_status: dioxus::prelude::Signal<String>,
) {
    let _idle_guard = crate::services::app_idle_service::begin_command_application();
    let format_name = format.display_name();
    debug_assert_ne!(format_name.len(), 0);
    debug_assert_eq!(format_name.trim(), format_name);

    let parse_result =
        seaglass_pipeline_io::pipeline_format::deserialize_pipeline_str(content, format);
    match parse_result {
        Ok(pipeline) => apply_loaded_pipeline(ApplyRequest {
            pipeline,
            description: "Import pipeline".to_string(),
            global_radio: &mut global_radio,
            command_history_radio: &mut command_history_radio,
            import_status: &mut import_status,
            status_text: StatusText {
                success: "Pipeline import completed. Application has been updated.".to_string(),
                error_prefix: "Error importing pipeline",
            },
        }),
        Err(error) => {
            import_status.set(format!("Error parsing pipeline: {error}"));
        }
    }
}

pub fn bytes(
    payload: &[u8],
    format: seaglass_pipeline_io::pipeline_format::PipelineFormat,
    mut global_radio: dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    mut command_history_radio: dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
    mut import_status: dioxus::prelude::Signal<String>,
) {
    let _idle_guard = crate::services::app_idle_service::begin_command_application();
    let format_name = format.display_name();
    debug_assert_ne!(format_name.len(), 0);
    debug_assert_eq!(format_name.trim(), format_name);

    match seaglass_pipeline_io::pipeline_format::deserialize_pipeline(payload, format) {
        Ok(pipeline) => apply_loaded_pipeline(ApplyRequest {
            pipeline,
            description: format!("Import {format_name} pipeline"),
            global_radio: &mut global_radio,
            command_history_radio: &mut command_history_radio,
            import_status: &mut import_status,
            status_text: StatusText {
                success: format!(
                    "Pipeline imported from {format_name} file. Application has been updated.",
                ),
                error_prefix: "Error importing pipeline",
            },
        }),
        Err(error) => {
            import_status.set(format!("Failed to load {format_name} file: {error}"));
        }
    }
}

struct StatusText {
    success: String,
    error_prefix: &'static str,
}

struct ImportStatusFacts {
    success: String,
    warnings: Vec<String>,
}

struct ApplyRequest<'a> {
    pipeline: seaglass_types::pipeline::Pipeline,
    description: String,
    global_radio: &'a mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    command_history_radio: &'a mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
    import_status: &'a mut dioxus::prelude::Signal<String>,
    status_text: StatusText,
}

fn apply_loaded_pipeline(request: ApplyRequest<'_>) {
    let ApplyRequest {
        pipeline,
        description,
        global_radio,
        command_history_radio,
        import_status,
        status_text,
    } = request;
    debug_assert_ne!(description.len(), 0);
    debug_assert_ne!(status_text.success.len(), 0);

    let (original_df, file_loaded) = {
        let current_state = global_radio.read();
        (current_state.original_df.clone(), current_state.file_loaded)
    };

    let command = Box::new(crate::commands::StateChangeCommand::new_at(
        description,
        seaglass_ui_model::history::HistoryActionType::PipelineImported,
        None,
        crate::time::command_timestamp(),
        move |current_pipeline| {
            *current_pipeline =
                seaglass_viewmodel::display::state_construction::merge_imported_pipeline(
                    pipeline,
                    original_df,
                    file_loaded,
                );
        },
    ));

    if let Err(error) =
        crate::commands::execute_command(command, global_radio, command_history_radio)
    {
        import_status.set(format_error(status_text.error_prefix, error));
        return;
    }

    super::history::save(global_radio, command_history_radio);
    set_success_status(global_radio, import_status, status_text.success);
}

fn format_error(error_prefix: &str, error: impl std::fmt::Display) -> String {
    if error_prefix.is_empty() {
        error.to_string()
    } else {
        format!("{error_prefix}: {error}")
    }
}

fn set_success_status(
    global_radio: &dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    import_status: &mut dioxus::prelude::Signal<String>,
    success: String,
) {
    let message = import_status_message(ImportStatusFacts {
        success,
        warnings: validate_contracts(global_radio),
    });
    import_status.set(message);
}

fn import_status_message(facts: ImportStatusFacts) -> String {
    if facts.warnings.is_empty() {
        return facts.success;
    }

    format!(
        "Pipeline imported with {} warning(s):\n{}",
        facts.warnings.len(),
        facts.warnings.join("\n"),
    )
}

fn validate_contracts(
    global_radio: &dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
) -> Vec<String> {
    let pipeline = global_radio.read();
    let pipeline_json = match serde_json::to_value(&*pipeline) {
        Ok(json) => json,
        Err(_) => return Vec::new(),
    };

    let metadata = crate::services::transformation_registry_service::list_transformation_metadata_for_contracts()
        .unwrap_or_default();
    let request = match prepare_import_validation(pipeline_json, metadata) {
        Ok(request) => request,
        Err(error) => return vec![error.to_string()],
    };
    let warnings: Vec<String> =
        seaglass_config_nickel::contract_validation::validate_pipeline_contracts(
            &request.pipeline_json,
            &request.metadata,
        )
        .into_iter()
        .map(|violation| violation.to_string())
        .collect();

    contract_validation_warnings::<String>(Ok(warnings))
        .unwrap_or_else(|error| vec![error.to_string()])
}

#[cfg(test)]
mod tests {
    const SUCCESS_MESSAGE: &str = "ok";

    #[test]
    fn status_text_keeps_success_message() {
        let status = super::StatusText {
            success: SUCCESS_MESSAGE.to_string(),
            error_prefix: "error",
        };

        assert_eq!(status.success, SUCCESS_MESSAGE);
    }

    #[test]
    fn import_status_message_uses_success_without_warnings() {
        let message = super::import_status_message(super::ImportStatusFacts {
            success: SUCCESS_MESSAGE.to_string(),
            warnings: Vec::new(),
        });

        assert_eq!(message, SUCCESS_MESSAGE);
    }

    #[test]
    fn import_status_message_reports_validation_warnings() {
        let message = super::import_status_message(super::ImportStatusFacts {
            success: SUCCESS_MESSAGE.to_string(),
            warnings: vec!["missing column".to_string()],
        });

        assert!(message.contains("1 warning"));
        assert!(message.contains("missing column"));
        assert!(!message.contains(SUCCESS_MESSAGE));
    }

    #[test]
    fn empty_error_prefix_omits_separator() {
        let message = super::format_error("", "failed");

        assert_eq!(message, "failed");
    }
}
