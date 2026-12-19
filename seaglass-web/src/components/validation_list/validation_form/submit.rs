//! Submit handler shell for creating validation rules.

use dioxus_radio::prelude::Radio;

pub(super) struct Args {
    pub node_id: String,
    pub pipeline_radio: Radio<super::model::PipelineData, super::model::Channel>,
    pub history_radio: Radio<super::model::History, super::model::Channel>,
    pub signals: super::model::ValueSignals,
}

pub(super) fn handler(args: Args) -> impl FnMut(()) {
    let Args {
        node_id,
        mut pipeline_radio,
        mut history_radio,
        signals,
    } = args;
    move |_| {
        let values = super::model::read_values(signals);
        if !super::model::is_valid(&values) {
            tracing::error!("Name, expression, and error message are required");
            return;
        }
        debug_assert_ne!(values.error_message.trim().len(), 0);

        let Some(next_index) = ({
            let pipeline = pipeline_radio.read();
            super::model::next_position_for_node(&pipeline, &node_id)
        }) else {
            tracing::error!("Validation position does not fit in u32");
            return;
        };

        let rule = seaglass_validation_viewmodel::validation_form_logic::build_validation(
            super::model::draft(&values, next_index),
        );
        let command = Box::new(crate::commands::AddValidationCommand::new_at(
            node_id.clone(),
            rule,
            crate::time::command_timestamp(),
        ));
        if let Err(error) =
            crate::commands::execute_command(command, &mut pipeline_radio, &mut history_radio)
        {
            tracing::error!("Failed to add validation: {error}");
            return;
        }
        tracing::info!("Validation added successfully");
        super::model::reset(signals);
    }
}
