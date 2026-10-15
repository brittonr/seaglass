//! Column management panel component shell.

use dioxus::prelude::*;

type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;

type HistoryRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;

struct SetupApplyEffectArgs {
    should_apply: Memo<bool>,
    should_apply_operation: Signal<bool>,
    selected_columns: Signal<std::collections::HashSet<String>>,
    operation_mode: Signal<super::model::Mode>,
    available_columns: Signal<Vec<String>>,
    node_id: String,
    radio: PipelineRadio,
    command_history_radio: HistoryRadio,
    error_message: Signal<Option<String>>,
    success_message: Signal<Option<String>>,
}

/// Effect that runs when `should_apply` becomes true.
fn setup_apply_effect(args: SetupApplyEffectArgs) {
    let SetupApplyEffectArgs {
        should_apply,
        mut should_apply_operation,
        mut selected_columns,
        mut operation_mode,
        available_columns,
        node_id,
        mut radio,
        mut command_history_radio,
        mut error_message,
        mut success_message,
    } = args;
    debug_assert!(!node_id.is_empty());
    debug_assert!(available_columns.read().iter().all(|name| !name.is_empty()),);

    use_effect(move || {
        if !should_apply() {
            return;
        }
        spawn(async move {
            should_apply_operation.set(false);
        });

        let selected: Vec<String> = (*selected_columns.read()).iter().cloned().collect();
        let mode = operation_mode.read().clone();
        let prepared = super::model::prepare_operation(&mode, &selected, &available_columns.read());

        match prepared {
            Ok((transformation, column_count)) => {
                let command = Box::new(crate::commands::AddTransformationCommand::new_at(
                    node_id.clone(),
                    transformation,
                    crate::time::command_timestamp(),
                ));
                if let Err(error) = crate::commands::execute_command(
                    command,
                    &mut radio,
                    &mut command_history_radio,
                ) {
                    error_message.set(Some(super::model::failure_message(&error)));
                } else {
                    success_message.set(Some(super::model::success_message(&mode, column_count)));
                    selected_columns.set(std::collections::HashSet::new());
                    operation_mode.set(super::model::Mode::None);
                }
            }
            Err(error) => error_message.set(Some(error)),
        }
    });
}

/// Build the execute button click handler.
fn make_execute_handler(
    selected_columns: Signal<std::collections::HashSet<String>>,
    operation_mode: Signal<super::model::Mode>,
    mut error_message: Signal<Option<String>>,
    mut success_message: Signal<Option<String>>,
    mut should_apply_operation: Signal<bool>,
) -> impl FnMut(MouseEvent) {
    move |_| {
        let columns = selected_columns.read().clone();
        let mode = operation_mode.read().clone();
        if !super::model::can_execute(&columns, &mode) {
            error_message.set(Some(super::model::SELECT_REQUIRED_MESSAGE.to_string()));
            return;
        }
        error_message.set(None);
        success_message.set(None);
        should_apply_operation.set(true);
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct Props {
    pub data_frame: Option<seaglass_viewmodel::display::domain_types::SharedDataFrame>,
    pub node_id: String,
    pub radio: PipelineRadio,
    pub command_history_radio: HistoryRadio,
}

#[component]
pub fn View(props: Props) -> Element {
    let Props {
        data_frame,
        node_id,
        radio,
        command_history_radio,
    } = props;
    let state =
        crate::hooks::use_column_panel_state(data_frame.clone(), radio, command_history_radio);

    let operation_mode = state.operation_mode;
    let selected_columns = state.selected_columns;
    let available_columns = state.available_columns;
    let error_message = state.error_message;
    let success_message = state.success_message;
    let should_apply_operation = state.should_apply_operation;

    let should_apply = use_memo(move || should_apply_operation());
    setup_apply_effect(SetupApplyEffectArgs {
        should_apply,
        should_apply_operation,
        selected_columns,
        operation_mode,
        available_columns: available_columns.clone(),
        node_id: node_id.clone(),
        radio,
        command_history_radio,
        error_message,
        success_message,
    });
    let execute_operation = make_execute_handler(
        selected_columns,
        operation_mode,
        error_message,
        success_message,
        should_apply_operation,
    );

    rsx! {
        div {
            class: "panel panel-column-management flex flex-col h-full p-md",
            "data-testid": "column-management-panel",
            Header { can_undo: state.can_undo, can_redo: state.can_redo, radio, command_history_radio }
            Messages { error_message, success_message, operation_mode, real_time_validation: state.real_time_validation }
            super::operation::Selector { operation_mode, selected_columns, available_columns: available_columns.read().clone() }
            super::selection::Section {
                operation_mode: operation_mode.read().clone(),
                available_columns: available_columns.read().clone(),
                selected_columns,
                column_types: state.column_types.read().clone(),
                protected_columns: state.protected_columns.iter().cloned().collect(),
                column_dependencies: state.column_dependencies,
            }
            super::operation::Execute { operation_mode, selected_columns, execute_operation }
        }
        Confirmation {
            show_validation_dialog: state.show_validation_dialog,
            pending_validation: state.pending_validation,
            operation_mode,
            should_apply_operation,
        }
    }
}

/// Alert messages and real-time validation display.
#[component]
fn Messages(
    error_message: Signal<Option<String>>,
    success_message: Signal<Option<String>>,
    operation_mode: Signal<super::model::Mode>,
    real_time_validation: Signal<seaglass_validation_core::validation::ValidationResult>,
) -> Element {
    rsx! {
        if let Some(error) = error_message() {
            div { class: "alert alert-error mb-sm", "{error}" }
        }
        if let Some(success) = success_message() {
            div { class: "alert alert-success mb-sm", "{success}" }
        }
        if !matches!(*operation_mode.read(), super::model::Mode::None) {
            crate::components::validation_display::ValidationDisplay {
                validation_result: (*real_time_validation.read()).clone(),
                show_details: false,
            }
        }
    }
}

/// Validation confirmation dialog overlay.
#[component]
fn Confirmation(
    mut show_validation_dialog: Signal<bool>,
    pending_validation: Signal<seaglass_validation_core::validation::ValidationResult>,
    operation_mode: Signal<super::model::Mode>,
    mut should_apply_operation: Signal<bool>,
) -> Element {
    if !*show_validation_dialog.read() {
        return rsx! {};
    }
    rsx! {
        crate::components::validation_display::ValidationDialog {
            validation_result: (*pending_validation.read()).clone(),
            operation_name: seaglass_viewmodel::display::column_panel_logic::format_operation_name(&operation_mode.read()).to_string(),
            on_confirm: move |_| {
                show_validation_dialog.set(false);
                should_apply_operation.set(true);
            },
            on_cancel: move |_| { show_validation_dialog.set(false); },
        }
    }
}

/// Panel header with undo/redo controls.
#[component]
fn Header(
    can_undo: bool,
    can_redo: bool,
    mut radio: PipelineRadio,
    mut command_history_radio: HistoryRadio,
) -> Element {
    rsx! {
        div {
            class: "panel-header flex justify-between items-center mb-md",
            h3 { class: "m-0", "Column Management" }
            div {
                class: "history-controls flex gap-sm",
                button {
                    class: "btn btn-secondary btn-sm",
                    disabled: !can_undo,
                    onclick: move |_| {
                        if let Err(error) = crate::commands::undo_command(&mut radio, &mut command_history_radio) {
                            tracing::error!("Failed to undo: {error}");
                        }
                    },
                    "↶ Undo"
                }
                button {
                    class: "btn btn-secondary btn-sm",
                    disabled: !can_redo,
                    onclick: move |_| {
                        if let Err(error) = crate::commands::redo_command(&mut radio, &mut command_history_radio) {
                            tracing::error!("Failed to redo: {error}");
                        }
                    },
                    "↷ Redo"
                }
            }
        }
    }
}
