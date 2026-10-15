//! State persistence helpers for command-driven edits.

pub fn save(
    global_radio: &dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    _command_history_radio: &dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
) {
    let pipeline = global_radio.read();

    crate::services::document_persistence::save_pipeline_document(&pipeline);
}
