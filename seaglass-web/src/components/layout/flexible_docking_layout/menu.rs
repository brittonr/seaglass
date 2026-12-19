//! Imperative shell: menu bar and dropdown components for the docking layout.
//!
//! This module contains:
//! - `MenuDropdownOverlay`: The dropdown menu that appears when clicking menu items
//! - `MenuBarPanel`: The menu bar with File/Edit/View/Pipeline/Help buttons
//! - Theme switching functionality
//!
//! AIDEV-NOTE: Platform conditionals for theme functionality are legitimate -
//! localStorage theme persistence and DOM manipulation are WASM/browser-specific.

use dioxus::prelude::*;
use dioxus_radio::prelude::Radio;
use seaglass_display_model::menu_logic::toggle_menu_dropdown;
use seaglass_display_model::style_builders;

use super::types::MenuDropdownState;
use crate::commands::CommandHistory;
use crate::models::DataChannel;
use seaglass_types::pipeline::Pipeline;

/// Vertical offset for dropdown menus below the menu bar button
const MENU_GAP: i32 = 25;
const _: () = assert!(MENU_GAP > 0);

/// Apply a theme to the document
///
/// # Arguments
/// * `theme_name` - The theme identifier ("light", "dark", or "retro")
/// * `data_theme_value` - The value to set on data-theme attribute (None for light)
#[cfg(target_arch = "wasm32")]
fn apply_theme(theme_name: &str, data_theme_value: Option<&str>) {
    use dioxus_sdk::storage::{LocalStorage, StorageBacking};

    crate::services::theme_service::set_root_data_theme(data_theme_value);
    LocalStorage::set("terminal-theme".to_string(), &theme_name.to_string());
}

/// Get the current theme from localStorage
#[cfg(target_arch = "wasm32")]
fn get_current_theme() -> String {
    use dioxus_sdk::storage::{LocalStorage, StorageBacking};
    LocalStorage::get::<String>(&"terminal-theme".to_string())
        .unwrap_or_else(|| "light".to_string())
}

/// Menu dropdown overlay component - renders at root level above all zones.
///
/// Holds the pipeline radios for file import: `FileReader.onload` fires after the dropdown
/// item unmounts, and a handle taken there panics in dioxus-radio with `ValueDroppedError`.
#[component]
pub fn MenuDropdownOverlay(
    state: Signal<Option<MenuDropdownState>>,
    show_template_picker: Signal<bool>,
) -> Element {
    use crate::hooks::use_pipeline_radios_mut;

    let dropdown = state().clone();
    let (file_global_radio, file_command_history_radio) = use_pipeline_radios_mut();
    let upload_feedback = use_signal(String::new);

    match dropdown {
        Some(MenuDropdownState { menu, x, y }) => {
            rsx! {
                // Invisible overlay to close menu on outside click
                div {
                    class: "menu-overlay-backdrop",
                    onmousedown: move |evt| {
                        evt.stop_propagation();
                        state.set(None);
                    },
                    onclick: move |evt| {
                        evt.stop_propagation();
                        state.set(None);
                    },
                }

                // The actual dropdown
                div {
                    class: "menu-dropdown-root",
                    style: "{style_builders::menu_dropdown_style(x, y)}",
                    "data-testid": "{menu}-menu-dropdown",
                    // Stop all mouse events from propagating through
                    onmousedown: move |evt| { evt.stop_propagation(); },
                    onmouseup: move |evt| { evt.stop_propagation(); },
                    onclick: move |evt| { evt.stop_propagation(); },

                    // Render menu items based on which menu is open
                    {
                        match menu.as_str() {
                            "file" => rsx! {
                                FileMenu {
                                    state,
                                    show_template_picker,
                                    global_radio: file_global_radio,
                                    command_history_radio: file_command_history_radio,
                                    status: upload_feedback,
                                }
                            },
                            "edit" => rsx! { EditMenu { state } },
                            "view" => rsx! { ViewMenu { state } },
                            "pipeline" => rsx! { PipelineMenu { state } },
                            "help" => rsx! { HelpMenu { state } },
                            _ => rsx! {}
                        }
                    }
                }
            }
        }
        None => rsx! {},
    }
}

/// File menu items
#[component]
fn FileMenu(
    state: Signal<Option<MenuDropdownState>>,
    show_template_picker: Signal<bool>,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
    status: Signal<String>,
) -> Element {
    rsx! {
        MenuButton { label: "New from Template...", testid: Some("new-template-button"), state,
            on_click: move || show_template_picker.set(true),
        }
        FileOpenLabel {
            state,
            accept: ".csv,.json,.parquet,.xml".to_string(),
            label: "Open Data File...".to_string(),
            testid: "open-data-file-label",
        }
        PipelineOpenLabel { state, global_radio, command_history_radio, status }
        div { class: "menu-separator" }
        FileSaveExportSection { state, global_radio }
    }
}

/// File open label with hidden file input
#[component]
fn FileOpenLabel(
    state: Signal<Option<MenuDropdownState>>,
    accept: String,
    label: String,
    testid: &'static str,
) -> Element {
    rsx! {
        label { class: "menu-dropdown-item menu-item-base", "data-testid": testid,
            onmousedown: move |evt| evt.stop_propagation(),
            input {
                r#type: "file", class: "hidden", accept: "{accept}",
                onchange: move |evt: Event<FormData>| {
                    trace!("File selected from menu"); state.set(None);
                    if let Some(f) = evt.files().first() { trace!("File to process: {}", f.name()); }
                },
            }
            "{label}"
        }
    }
}

/// Pipeline file open label with import handler
#[component]
fn PipelineOpenLabel(
    state: Signal<Option<MenuDropdownState>>,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
    status: Signal<String>,
) -> Element {
    rsx! {
        label { class: "menu-dropdown-item menu-item-base", "data-testid": "open-pipeline-label",
            onmousedown: move |evt| evt.stop_propagation(),
            input {
                id: "open-pipeline-input", r#type: "file", class: "hidden",
                accept: ".sg,.ncl,.json", "data-testid": "open-pipeline-input",
                onchange: move |evt: Event<FormData>| {
                    state.set(None);
                    crate::services::file_import_service::handle_pipeline_file_import(
                        evt, global_radio, command_history_radio, status,
                    );
                },
            }
            "Open Pipeline..."
        }
    }
}

/// Save + export buttons
#[component]
fn FileSaveExportSection(
    state: Signal<Option<MenuDropdownState>>,
    global_radio: Radio<Pipeline, DataChannel>,
) -> Element {
    use crate::services::pipeline_save_service::{save_pipeline, SaveFormat};
    let save = move |fmt: SaveFormat| {
        move || {
            let pipeline = global_radio.read();
            if let Err(e) = save_pipeline(&pipeline, fmt) {
                tracing::error!("Save failed: {e}");
            }
        }
    };
    rsx! {
        MenuButton { label: "Save Pipeline", testid: Some("save-pipeline-button"), state,
            on_click: save(SaveFormat::SeaglassBinary) }
        div { class: "menu-item-header", "Export as" }
        MenuButton { label: "Nickel (.ncl)", testid: Some("export-nickel-button"), state,
            on_click: save(SaveFormat::Nickel) }
        MenuButton { label: "JSON (.json)", testid: Some("export-json-button"), state,
            on_click: save(SaveFormat::Json) }
    }
}

/// Edit menu items
#[component]
fn EditMenu(state: Signal<Option<MenuDropdownState>>) -> Element {
    use crate::hooks::use_pipeline_radios_mut;

    let (mut global_radio, mut command_history_radio) = use_pipeline_radios_mut();

    rsx! {
        MenuButton {
            label: "Undo",
            testid: Some("edit-menu-undo"),
            state,
            on_click: move || {
                if let Err(e) = crate::commands::undo_command(&mut global_radio, &mut command_history_radio) {
                    tracing::error!("Undo failed: {e}");
                }
            }
        }
        MenuButton {
            label: "Redo",
            testid: Some("edit-menu-redo"),
            state,
            on_click: move || {
                if let Err(e) = crate::commands::redo_command(&mut global_radio, &mut command_history_radio) {
                    tracing::error!("Redo failed: {e}");
                }
            }
        }
        div { class: "menu-separator" }
        MenuButton {
            label: "Copy Table as TSV",
            testid: Some("edit-copy-table-tsv"),
            state,
            on_click: move || {
                let pipeline = global_radio.read();
                match crate::services::menu::action::selected_node_tsv(&pipeline) {
                    Ok(tsv) => {
                        let rows = tsv.lines().count().saturating_sub(1);
                        if crate::services::clipboard_service::copy_to_clipboard(&tsv) {
                            tracing::info!("Copied {rows} rows to clipboard");
                        } else {
                            tracing::warn!("Clipboard copy request could not be started");
                        }
                    }
                    Err(e) => tracing::warn!("Nothing to copy: {e}"),
                }
            }
        }
    }
}

/// View menu items with theme switching
#[component]
fn ViewMenu(state: Signal<Option<MenuDropdownState>>) -> Element {
    use crate::services::flexible_docking_service::{FlexibleDockingService, SidebarSide};

    let mut docking_service = use_context::<FlexibleDockingService>();
    let is_left_visible = *docking_service.left_sidebar_visible.read();
    let sidebar_label: &'static str = if is_left_visible {
        "Hide Left Sidebar"
    } else {
        "Show Left Sidebar"
    };

    rsx! {
        div { class: "menu-item-header", "Theme" }
        ThemeButton {
            theme_name: "light",
            display_name: "Light Terminal",
            data_theme_value: None,
            testid: "view-theme-light",
            state,
        }
        ThemeButton {
            theme_name: "dark",
            display_name: "Dark Terminal",
            data_theme_value: Some("dark-terminal"),
            testid: "view-theme-dark",
            state,
        }
        ThemeButton {
            theme_name: "retro",
            display_name: "Retro Terminal (Green)",
            data_theme_value: Some("retro-terminal"),
            testid: "view-theme-retro",
            state,
        }
        div { class: "menu-separator" }
        MenuButton {
            label: sidebar_label,
            testid: Some("view-toggle-left-sidebar"),
            state,
            on_click: move || {
                docking_service.toggle_sidebar(SidebarSide::Left);
            }
        }
    }
}

/// Pipeline menu items
#[component]
fn PipelineMenu(state: Signal<Option<MenuDropdownState>>) -> Element {
    use crate::hooks::use_pipeline_radios_mut;

    let (mut global_radio, mut command_history_radio) = use_pipeline_radios_mut();

    rsx! {
        MenuButton {
            label: "Add Node",
            testid: Some("pipeline-add-node-button"),
            state,
            on_click: move || {
                trace!("Add node clicked - executing");
                if let Err(e) = crate::services::menu::action::Handler::handle_add_node(
                    &mut command_history_radio,
                    &mut global_radio,
                ) {
                    tracing::error!("Failed to add node: {}", e);
                }
            }
        }
        MenuButton {
            label: "Run Pipeline",
            testid: Some("pipeline-run-pipeline-button"),
            state,
            on_click: move || {
                trace!("Run pipeline clicked - executing");
                if global_radio.read().pipeline.is_empty() {
                    trace!("No node available to run pipeline on");
                    return;
                }

                let command = Box::new(
                    seaglass_viewmodel::commands::run_pipeline_command::RunPipelineCommand::new_at(
                        crate::time::command_timestamp(),
                        Box::new(seaglass_viewmodel::adapters::execution::RuntimeAdapter),
                    ),
                );
                if let Err(e) = crate::commands::execute_command(
                    command,
                    &mut global_radio,
                    &mut command_history_radio,
                ) {
                    tracing::error!("Failed to run pipeline: {}", e);
                }
            }
        }
        div { class: "menu-separator" }
        MenuButton {
            label: "Validate",
            state,
            on_click: move || {
                let node_id = {
                    let pipeline = global_radio.read();
                    pipeline.selected_node_id.clone()
                };
                if let Some(id) = node_id {
                    if let Err(e) = crate::services::state::transform::apply_validations_for_node(
                        &id,
                        &mut global_radio,
                        &mut command_history_radio,
                    ) {
                        tracing::error!("Validation failed: {e}");
                    }
                } else {
                    tracing::warn!("No node selected for validation");
                }
            }
        }
    }
}

/// Help menu items
#[component]
fn HelpMenu(state: Signal<Option<MenuDropdownState>>) -> Element {
    rsx! {
        MenuButton {
            label: "Documentation",
            testid: Some("help-documentation"),
            state,
            on_click: move || {
                crate::services::navigation_service::open_external_url(
                    "https://github.com/brittonr/seaglass",
                );
            }
        }
        MenuButton {
            label: "About Seaglass",
            testid: Some("help-about"),
            state,
            on_click: move || {
                crate::services::navigation_service::show_about_dialog();
            }
        }
    }
}

/// Reusable menu button component
#[component]
fn MenuButton(
    label: &'static str,
    state: Signal<Option<MenuDropdownState>>,
    on_click: EventHandler<()>,
    #[props(default)] testid: Option<&'static str>,
) -> Element {
    rsx! {
        button {
            class: "menu-dropdown-item menu-item-base",
            "data-testid": testid.unwrap_or_default(),
            onmousedown: move |evt| { evt.stop_propagation(); },
            onclick: move |evt| {
                evt.stop_propagation();
                on_click.call(());
                state.set(None);
            },
            "{label}"
        }
    }
}

/// Theme button component - reduces duplication in view menu
#[component]
fn ThemeButton(
    theme_name: &'static str,
    display_name: &'static str,
    data_theme_value: Option<&'static str>,
    testid: &'static str,
    state: Signal<Option<MenuDropdownState>>,
) -> Element {
    #[cfg(target_arch = "wasm32")]
    let is_active = get_current_theme() == theme_name;
    #[cfg(not(target_arch = "wasm32"))]
    let is_active = false;

    let prefix = if is_active { "* " } else { "  " };

    rsx! {
        button {
            class: "menu-dropdown-item menu-item-base",
            "data-testid": testid,
            onmousedown: move |evt| { evt.stop_propagation(); },
            onclick: move |evt| {
                evt.stop_propagation();
                #[cfg(target_arch = "wasm32")]
                apply_theme(theme_name, data_theme_value);
                trace!("{} theme selected", display_name);
                state.set(None);
            },
            "{prefix}{display_name}"
        }
    }
}

/// Simple menu bar panel component for the docking layout
#[component]
pub fn MenuBarPanel() -> Element {
    // Get the dropdown state from context
    let mut dropdown_state = use_context::<Signal<Option<MenuDropdownState>>>();

    // Check if a menu is active
    let is_menu_active =
        move |menu: &str| dropdown_state().as_ref().is_some_and(|s| s.menu == menu);

    // Shared toggle handler: uses pure function to compute next dropdown state
    let mut toggle_menu = move |menu_id: &'static str, evt: Event<MouseData>| {
        let coords = evt.client_coordinates();
        let x = coords.x as i32;
        let y = coords.y as i32 + MENU_GAP;
        let current_menu = dropdown_state().as_ref().map(|s| s.menu.clone());
        match toggle_menu_dropdown(current_menu.as_deref(), menu_id, x, y) {
            Some((menu, x, y)) => dropdown_state.set(Some(MenuDropdownState { menu, x, y })),
            None => dropdown_state.set(None),
        }
    };

    rsx! {
        div {
            class: "menu-bar-container",

            MenuBarButton {
                label: "File",
                menu_id: "file",
                is_active: is_menu_active("file"),
                on_click: move |evt: Event<MouseData>| { toggle_menu("file", evt); },
            }
            MenuBarButton {
                label: "Edit",
                menu_id: "edit",
                is_active: is_menu_active("edit"),
                on_click: move |evt: Event<MouseData>| { toggle_menu("edit", evt); },
            }
            MenuBarButton {
                label: "View",
                menu_id: "view",
                is_active: is_menu_active("view"),
                on_click: move |evt: Event<MouseData>| { toggle_menu("view", evt); },
            }
            MenuBarButton {
                label: "Pipeline",
                menu_id: "pipeline",
                is_active: is_menu_active("pipeline"),
                on_click: move |evt: Event<MouseData>| { toggle_menu("pipeline", evt); },
            }
            MenuBarButton {
                label: "Help",
                menu_id: "help",
                is_active: is_menu_active("help"),
                on_click: move |evt: Event<MouseData>| { toggle_menu("help", evt); },
            }

            CommandPaletteButton {}
        }
    }
}

/// Button that opens the command palette.
/// Reads show_command_palette signal from context.
#[component]
fn CommandPaletteButton() -> Element {
    let mut show_palette: Signal<bool> = use_context();

    rsx! {
        button {
            class: "menu-button command-palette-btn",
            onclick: move |_| { show_palette.set(true); },
            title: "Open Command Palette (Ctrl+/)",
            "⌘ Commands"
        }
    }
}

/// Menu bar button component
#[component]
fn MenuBarButton(
    label: &'static str,
    menu_id: &'static str,
    is_active: bool,
    on_click: EventHandler<Event<MouseData>>,
) -> Element {
    rsx! {
        button {
            class: if is_active { "menu-button active" } else { "menu-button" },
            "data-testid": "{menu_id}-menu",
            onclick: move |evt| on_click.call(evt),
            "{label}"
        }
    }
}
