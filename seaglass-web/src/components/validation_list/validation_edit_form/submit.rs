//! Submit handler shell for updating validation rules.

use dioxus::prelude::EventHandler;
use dioxus_radio::prelude::Radio;

pub(super) struct Args<'a> {
    pub node_id: &'a str,
    pub index: usize,
    pub signals: super::model::ValueSignals,
    pub pipeline_radio: &'a mut Radio<super::model::PipelineData, super::model::Channel>,
    pub history_radio: &'a mut Radio<super::model::History, super::model::Channel>,
    pub on_close: &'a EventHandler<()>,
}

pub(super) fn update(args: Args<'_>) {
    let Args {
        node_id,
        index,
        signals,
        pipeline_radio,
        history_radio,
        on_close,
    } = args;
    let values = super::model::read_values(signals);

    if !super::model::is_valid(&values) {
        tracing::error!("Required fields missing while editing validation");
        return;
    }
    debug_assert!(!values.name.trim().is_empty());
    debug_assert!(!values.expression.trim().is_empty());
    debug_assert!(!values.error_message.trim().is_empty());

    let Some(position) = super::model::position_from_index(index) else {
        tracing::error!("Validation index does not fit in u32");
        return;
    };
    let updated = seaglass_validation_viewmodel::validation_form_logic::build_validation(
        super::model::draft(&values, position),
    );
    let Some(rule_index) = super::model::index_to_u64(index) else {
        tracing::error!("Validation index does not fit in u64");
        return;
    };
    let command = Box::new(crate::commands::UpdateValidationCommand::new_at(
        node_id.to_string(),
        rule_index,
        updated,
        crate::time::command_timestamp(),
    ));

    if let Err(error) = crate::commands::execute_command(command, pipeline_radio, history_radio) {
        tracing::error!("Failed to update validation: {error}");
        return;
    }

    tracing::info!("Validation updated successfully");
    on_close.call(());
}
