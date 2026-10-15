#![allow(dead_code)]
//! State mutation service shells.

pub mod history;
pub mod import;
pub mod node;
pub mod port;
pub mod transform;

pub struct Change<F> {
    pub description: String,
    pub action_type: seaglass_ui_model::history::HistoryActionType,
    pub affected_node_id: Option<String>,
    pub change_fn: F,
}

#[cfg(not(target_arch = "wasm32"))]
pub fn apply_command<F>(
    command_history: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    change: Change<F>,
) -> Result<(), crate::commands::CommandError>
where
    F: FnOnce(&mut seaglass_types::pipeline::Pipeline) + Send + Sync + 'static,
{
    let _idle_guard = crate::services::app_idle_service::begin_command_application();
    let command = Box::new(crate::commands::StateChangeCommand::new_at(
        change.description,
        change.action_type,
        change.affected_node_id,
        crate::time::command_timestamp(),
        change.change_fn,
    ));

    crate::commands::execute_command(command, global_radio, command_history)
}

#[cfg(target_arch = "wasm32")]
pub fn apply_command<F>(
    command_history: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    change: Change<F>,
) -> Result<(), crate::commands::CommandError>
where
    F: FnOnce(&mut seaglass_types::pipeline::Pipeline) + 'static,
{
    let _idle_guard = crate::services::app_idle_service::begin_command_application();
    let command = Box::new(crate::commands::StateChangeCommand::new_at(
        change.description,
        change.action_type,
        change.affected_node_id,
        crate::time::command_timestamp(),
        change.change_fn,
    ));

    crate::commands::execute_command(command, global_radio, command_history)
}
