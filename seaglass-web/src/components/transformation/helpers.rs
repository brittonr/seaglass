use dioxus::prelude::*;

// Re-export pure transformation helpers from viewmodel.
pub use seaglass_viewmodel::display::transformation_helpers::*;

/// State signals for transformation editing.
#[derive(Clone, PartialEq)]
pub struct State {
    pub column_signal: Signal<Option<String>>,
    pub validation_error: Signal<String>,
    pub output_column_signal: Signal<String>,
    pub output_validation_error: Signal<String>,
    pub output_mode_signal: Signal<String>,
}

/// Event handlers for transformation actions.
#[derive(Clone, PartialEq)]
pub struct Handlers {
    pub toggle: EventHandler<MouseEvent>,
    pub move_up: EventHandler<MouseEvent>,
    pub move_down: EventHandler<MouseEvent>,
    pub remove: EventHandler<MouseEvent>,
    pub duplicate: EventHandler<MouseEvent>,
}

/// Result of fetching transformation data.
#[derive(Clone, Debug)]
pub struct Data {
    pub transformation: seaglass_types::pipeline::Transformation,
    pub node_id: String,
}

#[derive(Clone)]
pub(crate) struct CommandContext {
    pub data: Data,
    pub n: usize,
    pub node_radio: dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    pub command_history_radio:
        dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ColumnUpdateSignals {
    pub column_signal: Signal<Option<String>>,
    pub validation_error: Signal<String>,
}

pub(crate) struct OutputModeToggleRequest<'a> {
    pub current_mode: &'a str,
    pub column_name: &'a str,
    pub current_output_column: &'a str,
}

fn command_index(n: usize) -> Result<u64, crate::commands::CommandError> {
    checked_command_index(n, u128::from(u64::MAX))
}

fn checked_command_index(n: usize, max: u128) -> Result<u64, crate::commands::CommandError> {
    let value = n as u128;
    if value > max {
        Err(crate::commands::CommandError::InvalidState(format!(
            "transformation index {n} does not fit in u64"
        )))
    } else {
        Ok(n as u64)
    }
}

/// Initialize state signals for transformation editing.
pub fn initialize_state(transformation: &seaglass_types::pipeline::Transformation) -> State {
    let (mode_str, output_column, column) =
        seaglass_viewmodel::display::transformation_helpers::compute_initial_output_state(
            transformation,
        );

    State {
        column_signal: use_signal(|| Some(column)),
        validation_error: use_signal(String::new),
        output_column_signal: use_signal(|| output_column),
        output_validation_error: use_signal(String::new),
        output_mode_signal: use_signal(|| mode_str),
    }
}

/// Re-export from the facade.
pub use crate::services::node_data_service::get_columns_from_dataframe;

/// Create event handlers for transformation actions.
pub(crate) fn create_event_handlers(context: CommandContext, cap: usize) -> Handlers {
    debug_assert!(context.n <= cap);
    debug_assert!(!context.data.node_id.is_empty());

    let node_id = context.data.node_id.clone();
    let transformation = context.data.transformation.clone();
    let n = context.n;
    let radio = context.node_radio;
    let hist = context.command_history_radio;

    Handlers {
        toggle: command_handler("toggle transformation", {
            let node_id = node_id.clone();
            move || {
                crate::components::transformation::event::toggle(node_id.clone(), n, &radio, &hist)
            }
        }),
        move_up: command_handler("move transformation up", {
            let node_id = node_id.clone();
            move || {
                crate::components::transformation::event::move_up(
                    crate::components::transformation::event::MoveArgs {
                        node_id: node_id.clone(),
                        n,
                        cap,
                        node_radio: &radio,
                        command_history_radio: &hist,
                    },
                )
            }
        }),
        move_down: command_handler("move transformation down", {
            let node_id = node_id.clone();
            move || {
                crate::components::transformation::event::move_down(
                    crate::components::transformation::event::MoveArgs {
                        node_id: node_id.clone(),
                        n,
                        cap,
                        node_radio: &radio,
                        command_history_radio: &hist,
                    },
                )
            }
        }),
        remove: command_handler("remove transformation", {
            let node_id = node_id.clone();
            move || {
                crate::components::transformation::event::remove(node_id.clone(), n, &radio, &hist)
            }
        }),
        duplicate: command_handler("duplicate transformation", move || {
            crate::components::transformation::event::duplicate(
                node_id.clone(),
                transformation.clone(),
                &radio,
                &hist,
            )
        }),
    }
}

fn command_handler<F>(label: &'static str, mut action: F) -> EventHandler<MouseEvent>
where
    F: FnMut() -> Result<(), crate::commands::CommandError> + 'static,
{
    debug_assert!(!label.is_empty());
    debug_assert!(!label.contains('\0'));
    EventHandler::new(move |_| {
        if let Err(error) = action() {
            tracing::error!("Failed to {label}: {error}");
        }
    })
}

/// Imperative shell: handle column update with validation.
pub(crate) fn handle_column_update(
    value: String,
    context: CommandContext,
    mut signals: ColumnUpdateSignals,
) {
    debug_assert!(value.len() <= value.capacity());
    debug_assert!(!context.data.node_id.is_empty());
    signals.validation_error.set(String::new());
    signals.column_signal.set(Some(value.clone()));

    let transform_index = match command_index(context.n) {
        Ok(index) => index,
        Err(error) => {
            tracing::error!("Failed to update column: {error}");
            return;
        }
    };

    let mut updated = context.data.transformation;
    updated.column = value;

    let mut node_radio = context.node_radio;
    let mut command_history_radio = context.command_history_radio;
    let command = Box::new(crate::commands::UpdateTransformationCommand::new_at(
        context.data.node_id,
        transform_index,
        updated,
        crate::time::merge_instant(),
        crate::time::command_timestamp(),
    ));
    if let Err(error) =
        crate::commands::execute_command(command, &mut node_radio, &mut command_history_radio)
    {
        tracing::error!("Failed to update column: {error}");
    }
}

/// Handle output mode toggle.
pub(crate) fn handle_output_mode_toggle(
    request: OutputModeToggleRequest<'_>,
    context: CommandContext,
) -> (String, String) {
    debug_assert!(!request.current_mode.is_empty());
    debug_assert!(!request.current_mode.contains('\0'));

    let transform_index = match command_index(context.n) {
        Ok(index) => index,
        Err(error) => {
            tracing::error!("Failed to toggle output mode: {error}");
            return (
                request.current_mode.to_string(),
                request.current_output_column.to_string(),
            );
        }
    };

    let (new_mode, new_output_column, output_mode) =
        compute_toggled_output_mode(OutputModeToggle {
            current_mode: request.current_mode,
            column_name: request.column_name,
            current_output_column: request.current_output_column,
        });

    let mut transformation = context.data.transformation;
    transformation.output_mode = output_mode;

    let mut node_radio = context.node_radio;
    let mut command_history_radio = context.command_history_radio;
    let command = Box::new(crate::commands::UpdateTransformationCommand::new_at(
        context.data.node_id,
        transform_index,
        transformation,
        crate::time::merge_instant(),
        crate::time::command_timestamp(),
    ));
    if let Err(error) =
        crate::commands::execute_command(command, &mut node_radio, &mut command_history_radio)
    {
        tracing::error!("Failed to toggle output mode: {error}");
    }

    (new_mode, new_output_column)
}

#[cfg(test)]
mod tests {
    const INDEX: usize = 4;
    const INDEX_U64: u64 = 4;
    const LOW_MAX: u128 = 3;

    #[test]
    fn checked_command_index_accepts_values_within_limit() {
        assert_eq!(
            super::checked_command_index(INDEX, u128::from(u64::MAX)).expect("index fits"),
            INDEX_U64
        );
    }

    #[test]
    fn checked_command_index_rejects_values_above_limit() {
        assert!(super::checked_command_index(INDEX, LOW_MAX).is_err());
    }
}
