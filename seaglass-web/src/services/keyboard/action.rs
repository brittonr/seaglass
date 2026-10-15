//! Side-effecting keyboard shortcut action executor.

use dioxus::prelude::WritableExt;

const MAX_HISTORY_REPEATS: usize = 5;

struct Notice<'a> {
    success_message: &'a str,
    failure_prefix: &'a str,
}

pub fn execute(action: super::manager::ShortcutAction, context: &mut super::manager::Context) {
    match action {
        super::manager::ShortcutAction::Undo => run_undo(context),
        super::manager::ShortcutAction::Redo => run_redo(context),
        super::manager::ShortcutAction::MultipleUndo => repeat_history(context, false),
        super::manager::ShortcutAction::MultipleRedo => repeat_history(context, true),
        super::manager::ShortcutAction::ToggleHistoryPanel => {
            toggle_signal(context.show_history_panel);
        }
        super::manager::ShortcutAction::ToggleDarkMode => toggle_dark_mode(context),
        super::manager::ShortcutAction::ToggleErrorPanel => toggle_signal(context.show_error_panel),
        super::manager::ShortcutAction::OpenCommandPalette => {
            context.show_command_palette.set(true);
        }
        super::manager::ShortcutAction::CustomizeLayout => customize_layout(context),
        super::manager::ShortcutAction::DeleteSelected => delete_selected_node(context),
        super::manager::ShortcutAction::SavePipeline => save_pipeline_shortcut(context),
        super::manager::ShortcutAction::OpenPipeline => {
            crate::services::wasm_file_reader::trigger_file_input("open-pipeline-input");
        }
    }
}

fn notify_result(
    context: &mut super::manager::Context,
    result: Result<(), Box<dyn std::error::Error>>,
    notice: Notice<'_>,
) {
    match result {
        Ok(()) => context
            .notification_service
            .add_success(*context.toasts, notice.success_message.to_string()),
        Err(error) => context.notification_service.add_error(
            *context.toasts,
            format!("{}: {error}", notice.failure_prefix),
        ),
    }
}

fn run_undo(context: &mut super::manager::Context) {
    let result = crate::commands::undo_command(context.global_radio, context.command_history_radio)
        .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) });
    notify_result(
        context,
        result,
        Notice {
            success_message: "Undo successful",
            failure_prefix: "Undo failed",
        },
    );
}

fn run_redo(context: &mut super::manager::Context) {
    let result = crate::commands::redo_command(context.global_radio, context.command_history_radio)
        .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) });
    notify_result(
        context,
        result,
        Notice {
            success_message: "Redo successful",
            failure_prefix: "Redo failed",
        },
    );
}

fn repeat_history(context: &mut super::manager::Context, redo: bool) {
    for _ in 0..MAX_HISTORY_REPEATS {
        let can_apply = {
            let history = context.command_history_radio.read();
            if redo {
                history.state().can_redo
            } else {
                history.state().can_undo
            }
        };
        if !can_apply {
            break;
        }

        let result = if redo {
            crate::commands::redo_command(context.global_radio, context.command_history_radio)
        } else {
            crate::commands::undo_command(context.global_radio, context.command_history_radio)
        };

        if let Err(error) = result {
            tracing::error!(
                "Failed to {}: {}",
                if redo { "redo" } else { "undo" },
                error,
            );
            break;
        }
    }
}

fn toggle_signal(signal: &mut dioxus::prelude::Signal<bool>) {
    signal.set(!signal());
}

fn toggle_dark_mode(context: &mut super::manager::Context) {
    let new_theme_name = {
        let mut theme_state = context.theme_radio.write();
        if theme_state.themes.is_empty() {
            None
        } else {
            let theme_count = theme_state.themes.len();
            assert!(theme_count != 0);
            debug_assert!(theme_state.themes.len() <= theme_state.themes.capacity());
            theme_state.current_theme_index =
                theme_state.current_theme_index.saturating_add(1) % theme_count;
            debug_assert!(theme_state.current_theme_index < theme_count);
            let name = theme_state.themes[theme_state.current_theme_index]
                .name
                .clone();
            drop(theme_state);
            <dioxus_sdk::storage::LocalStorage as dioxus_sdk::storage::StorageBacking>::set(
                "theme_state".to_string(),
                &*context.theme_radio.read(),
            );
            Some(name)
        }
    };

    let Some(new_theme_name) = new_theme_name else {
        context
            .notification_service
            .add_error(*context.toasts, "No themes available".to_string());
        return;
    };

    context.notification_service.add_info(
        *context.toasts,
        format!("Switched to {new_theme_name} theme"),
    );
}

fn customize_layout(context: &mut super::manager::Context) {
    if crate::config::FEATURE_FLAGS.is_flexible_layout_enabled() {
        context.show_layout_customization.set(true);
    } else {
        context.notification_service.add_warning(
            *context.toasts,
            "Layout customization requires flexible layout system. Enable with SEAGLASS_USE_FLEXIBLE_LAYOUT=true".to_string(),
        );
    }
}

fn delete_selected_node(context: &mut super::manager::Context) {
    let selected_node_id = context.global_radio.read().selected_node_id.clone();
    debug_assert!(selected_node_id.as_ref().is_none_or(|id| !id.is_empty()));
    debug_assert!(selected_node_id
        .as_ref()
        .is_none_or(|id| id.len() <= id.capacity()));
    let Some(node_id) = selected_node_id else {
        return;
    };

    let command = Box::new(crate::commands::DeleteNodeCommand::new_at(
        &node_id,
        crate::time::command_timestamp(),
    ));
    let result = crate::commands::execute_command(
        command,
        context.global_radio,
        context.command_history_radio,
    )
    .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) });
    notify_result(
        context,
        result,
        Notice {
            success_message: "Node deleted",
            failure_prefix: "Delete failed",
        },
    );
}

fn save_pipeline_shortcut(context: &mut super::manager::Context) {
    let pipeline = context.global_radio.read();
    let result = crate::services::pipeline_save_service::save_pipeline(
        &pipeline,
        crate::services::pipeline_save_service::SaveFormat::SeaglassBinary,
    )
    .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) });
    drop(pipeline);
    notify_result(
        context,
        result,
        Notice {
            success_message: "Pipeline saved",
            failure_prefix: "Save failed",
        },
    );
}
