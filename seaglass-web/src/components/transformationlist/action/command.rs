//! Command execution helpers for adding transformations.

use dioxus::prelude::*;

type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;
type HistoryRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;

pub(super) struct AddArgs<'a> {
    pub node_id: &'a str,
    pub transformation: seaglass_types::pipeline::Transformation,
    pub node_radio: &'a mut PipelineRadio,
    pub command_history_radio: &'a mut HistoryRadio,
    pub column_signal: Signal<String>,
    pub params_signal: Signal<String>,
    pub custom_signal: Signal<String>,
}

pub(super) struct FactoryArgs<'a> {
    pub kind: &'a str,
    pub col: &'a str,
    pub params: &'a str,
}

pub(super) fn execute_add(args: AddArgs<'_>) -> Result<(), String> {
    let AddArgs {
        node_id,
        transformation,
        node_radio,
        command_history_radio,
        mut column_signal,
        mut params_signal,
        mut custom_signal,
    } = args;
    debug_assert_ne!(node_id.len(), 0);
    debug_assert!(!node_id.contains('\0'));

    let cmd = Box::new(crate::commands::AddTransformationCommand::new_at(
        node_id.to_string(),
        transformation,
        crate::time::command_timestamp(),
    ));
    match crate::commands::execute_command(cmd, node_radio, command_history_radio) {
        Ok(()) => {
            tracing::info!("Transformation added successfully");
            column_signal.set(String::new());
            params_signal.set(String::new());
            custom_signal.set(String::new());
            Ok(())
        }
        Err(error) => {
            tracing::error!("Failed to add transformation: {error}");
            let diagnostic_message = format!("ADD_FAILED: {error}");
            crate::diagnostics::command_failure(crate::diagnostics::CommandFailure {
                component: "TransformationList",
                message: &diagnostic_message,
            });
            Err(error.to_string())
        }
    }
}

pub(super) fn create(
    args: FactoryArgs<'_>,
) -> Result<seaglass_types::pipeline::Transformation, String> {
    debug_assert_ne!(args.kind.len(), 0);
    debug_assert!(!args.kind.contains('\0'));

    match crate::services::transformation_registry_service::create_transformation(
        crate::services::transformation_registry_service::TransformationCreateRequest {
            kind: args.kind,
            column: args.col,
            params: args.params,
            separator: ",",
        },
    ) {
        Ok(transformation) => Ok(transformation),
        Err(error) => {
            tracing::error!("Failed to create transformation: {error}");
            Err(error.to_string())
        }
    }
}
