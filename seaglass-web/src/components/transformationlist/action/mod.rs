//! Handler for adding new transformations.

mod command;

use dioxus::prelude::*;

type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;
type HistoryRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;

pub(super) struct AddTransformationArgs<'a> {
    pub selected_node_id: &'a Option<String>,
    pub selected_transformation: &'a Signal<String>,
    pub column_name_signal: Signal<String>,
    pub params_signal: Signal<String>,
    pub output_mode_signal: &'a Signal<String>,
    pub custom_column_signal: Signal<String>,
    pub node_radio: &'a mut PipelineRadio,
    pub command_history_radio: &'a mut HistoryRadio,
}

pub(super) fn add(args: AddTransformationArgs<'_>) -> Result<(), String> {
    let AddTransformationArgs {
        selected_node_id,
        selected_transformation,
        column_name_signal,
        params_signal,
        output_mode_signal,
        custom_column_signal,
        node_radio,
        command_history_radio,
    } = args;
    let transformation_type = selected_transformation();
    debug_assert!(transformation_type.len() <= transformation_type.capacity());
    debug_assert!(!transformation_type.contains('\0'));
    if transformation_type.is_empty() {
        tracing::error!("No transformation type selected");
        return Err("Select a transformation type".to_string());
    }
    let Some(node_id) = selected_node_id else {
        tracing::error!("Node ID not found");
        return Err("Select a node before adding a transformation".to_string());
    };

    let column = column_name_signal.read().clone();
    let params = params_signal.read().clone();
    let mut transformation = command::create(command::FactoryArgs {
        kind: &transformation_type,
        col: &column,
        params: &params,
    })?;

    if !transformation.type_name.is_data_operation() {
        let mode = output_mode_signal.read().clone();
        transformation = match mode.as_str() {
            "newcolumn" => {
                let custom = custom_column_signal.read().clone();
                if custom.trim().is_empty() {
                    return Err("Enter a name for the new output column".to_string());
                }
                transformation.with_output_mode(seaglass_types::pipeline::OutputMode::CustomColumn(custom))
            }
            _ => transformation.with_output_mode(seaglass_types::pipeline::OutputMode::Replace),
        };
    }
    crate::diagnostics::transformation_action(crate::diagnostics::TransformationAction {
        node_id,
        action: "ADD_TRANSFORMATION_START",
        transformation_count: 0,
        details: None,
    });
    command::execute_add(command::AddArgs {
        node_id,
        transformation,
        node_radio,
        command_history_radio,
        column_signal: column_name_signal,
        params_signal,
        custom_signal: custom_column_signal,
    })
}
