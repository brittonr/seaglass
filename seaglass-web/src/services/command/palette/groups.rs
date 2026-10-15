//! Grouped command palette action shells.

use dioxus::prelude::WritableExt;

pub(super) fn handle_edit_action(
    action: &super::Action,
    global_radio: &mut super::PipelineRadio,
    command_history_radio: &mut super::HistoryRadio,
) -> bool {
    match action {
        super::Action::Undo => {
            if let Err(error) = crate::commands::undo_command(global_radio, command_history_radio) {
                tracing::error!("Command palette undo failed: {error}");
            }
            true
        }
        super::Action::Redo => {
            if let Err(error) = crate::commands::redo_command(global_radio, command_history_radio) {
                tracing::error!("Command palette redo failed: {error}");
            }
            true
        }
        super::Action::CopyCell => {
            tracing::info!("Copy cell: use Ctrl+C in the data table");
            true
        }
        _ => false,
    }
}

pub(super) fn handle_view_action(
    action: &super::Action,
    show_layout_customization: Option<dioxus::prelude::Signal<bool>>,
) -> bool {
    match action {
        super::Action::ToggleTheme => {
            toggle_css_theme();
            true
        }
        super::Action::ToggleSidebar => {
            tracing::info!("Toggle sidebar: use View menu or Ctrl+B");
            true
        }
        super::Action::SearchTable => {
            tracing::info!("Search table: use Ctrl+F in the data table");
            true
        }
        super::Action::ShowLayoutInfo {
            system_name,
            info_text,
        } => {
            tracing::debug!("Layout System Info:\n{info_text}");
            tracing::info!("Layout system info: {}", system_name);
            true
        }
        super::Action::CustomizeLayout { flexible_enabled } => {
            handle_customize_layout(*flexible_enabled, show_layout_customization);
            true
        }
        _ => false,
    }
}

pub(super) fn handle_file_action(
    action: &super::Action,
    global_radio: &mut super::PipelineRadio,
    command_history_radio: &mut super::HistoryRadio,
) -> bool {
    match action {
        super::Action::NewPipeline => {
            let mut pipeline = global_radio.write();
            **pipeline = seaglass_types::pipeline::Pipeline::new();
            let mut history = command_history_radio.write();
            history.clear();
            tracing::info!("New pipeline created");
            true
        }
        super::Action::OpenFile => {
            crate::services::wasm_file_reader::trigger_file_input("open-pipeline-input");
            true
        }
        super::Action::SavePipeline => {
            let pipeline = global_radio.read();
            if let Err(error) = crate::services::pipeline_save_service::save_pipeline(
                &pipeline,
                crate::services::pipeline_save_service::SaveFormat::SeaglassBinary,
            ) {
                tracing::error!("Save pipeline from palette failed: {error}");
            }
            true
        }
        _ => false,
    }
}

pub(super) fn handle_info_action(action: &super::Action) -> bool {
    match action {
        super::Action::AddValidation => {
            tracing::info!("Add validation: use the Validation panel");
            true
        }
        super::Action::RunValidations => {
            tracing::info!("Run validations: use the Validation panel or Ctrl+Shift+V");
            true
        }
        super::Action::GoToNode => {
            tracing::info!("Go to node: select a node in the canvas or node list");
            true
        }
        super::Action::ShowShortcuts => {
            tracing::info!(
                "Keyboard shortcuts: Ctrl+Z (undo), Ctrl+Shift+Z (redo), Ctrl+N (new pipeline), Ctrl+S (save), Ctrl+O (open), Delete (remove node)"
            );
            true
        }
        _ => false,
    }
}

fn toggle_css_theme() {
    let current_theme = crate::services::theme_service::get_current_theme();
    let new_theme = match current_theme {
        seaglass_ui::components::theme_switcher::Theme::Light => {
            seaglass_ui::components::theme_switcher::Theme::Dark
        }
        seaglass_ui::components::theme_switcher::Theme::Dark => {
            seaglass_ui::components::theme_switcher::Theme::Warm
        }
        seaglass_ui::components::theme_switcher::Theme::Warm => {
            seaglass_ui::components::theme_switcher::Theme::Light
        }
    };
    crate::services::theme_service::apply_theme(new_theme);
    tracing::info!("Theme changed to: {}", new_theme.label());
}

fn warn_layout_customization_disabled() {
    tracing::warn!(
        "Layout customization requires flexible layout system. \
         Enable with SEAGLASS_USE_FLEXIBLE_LAYOUT=true"
    );
}

fn warn_layout_customization_missing() {
    tracing::warn!(
        "Layout customization panel not properly initialized. \
         Try using Ctrl+Shift+L"
    );
}

fn handle_customize_layout(
    is_flexible_enabled: bool,
    show_layout_customization: Option<dioxus::prelude::Signal<bool>>,
) {
    if !is_flexible_enabled {
        warn_layout_customization_disabled();
        return;
    }

    match show_layout_customization {
        Some(mut signal) => {
            tracing::info!("Opening layout customization panel");
            signal.set(true);
        }
        None => {
            warn_layout_customization_missing();
        }
    }
}
