//! Imperative shell: layout preset management components.
//!
//! Why a separate module: Preset management involves both built-in presets
//! and custom user presets with persistence. This complexity benefits from
//! isolation to keep the orchestrator focused on composition.

use crate::services::flexible_docking_service::{FlexibleDockingService, TaskLayoutPreset};
use dioxus::prelude::*;

/// Built-in preset names - these are hardcoded in the core library.
const BUILTIN_PRESETS: [&str; BUILTIN_PRESET_COUNT] = ["default", "focus", "split", "debug"];
const BUILTIN_PRESET_COUNT: usize = 4;
const TASK_PRESET_BUTTON_COUNT: usize = 4;
const TASK_PRESET_TEST_ID_PREFIX: &str = "task-layout-preset-";
const TASK_PRESET_STATUS_TEST_ID: &str = "task-layout-preset-status";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoredPresetRoute {
    Builtin,
    Custom,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskPresetButtonConfig {
    pub name: &'static str,
    pub icon: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub testid: String,
    pub preset: TaskLayoutPreset,
}

/// Loads a preset by name, checking built-in presets first then custom.
pub fn load_preset(
    preset_name: &str,
    docking_service: &crate::services::flexible_docking_service::FlexibleDockingService,
) {
    match stored_preset_route(preset_name) {
        StoredPresetRoute::Builtin => load_builtin_preset(preset_name, docking_service),
        StoredPresetRoute::Custom => load_custom_preset(preset_name, docking_service),
    }
}

pub fn stored_preset_route(preset_name: &str) -> StoredPresetRoute {
    if BUILTIN_PRESETS.contains(&preset_name) {
        StoredPresetRoute::Builtin
    } else {
        StoredPresetRoute::Custom
    }
}

pub fn load_task_preset(
    preset: TaskLayoutPreset,
    docking_service: &FlexibleDockingService,
) -> Result<(), crate::services::flexible_docking_service::FlexibleDockingError> {
    let mut service = *docking_service;
    service.apply_task_layout_preset(preset)
}

pub fn task_preset_button_configs() -> Vec<TaskPresetButtonConfig> {
    let mut configs = Vec::with_capacity(TASK_PRESET_BUTTON_COUNT);
    for preset in TaskLayoutPreset::all() {
        configs.push(TaskPresetButtonConfig {
            name: preset.name(),
            icon: preset.icon(),
            label: preset.label(),
            description: preset.description(),
            testid: format!("{TASK_PRESET_TEST_ID_PREFIX}{}", preset.name()),
            preset,
        });
    }
    configs
}

/// Loads a built-in preset from the core library.
fn load_builtin_preset(
    preset_name: &str,
    docking_service: &crate::services::flexible_docking_service::FlexibleDockingService,
) {
    let tree = seaglass_ui_model::docking::builtin_flexible_layout(preset_name);
    let mut service = *docking_service;

    match tree.and_then(|tree| {
        service.load_preset(tree).map_err(|error| {
            seaglass_ui_model::docking::DockingPolicyError::Migration(error.to_string())
        })
    }) {
        Ok(()) => {
            tracing::info!("Loaded built-in layout preset: {}", preset_name);
        }
        Err(e) => {
            tracing::error!("Failed to build preset layout: {}", e);
        }
    }
}

/// Loads a custom preset from storage.
fn load_custom_preset(
    preset_name: &str,
    docking_service: &crate::services::flexible_docking_service::FlexibleDockingService,
) {
    let storage_service = crate::services::preset_storage_service::Store::new();

    if let Some(layout) = storage_service.load_preset(preset_name) {
        let mut service = *docking_service;
        service.adapter.write().set_layout_tree(layout);
        tracing::info!("Loaded custom layout preset: {}", preset_name);
    } else {
        tracing::error!("Custom preset not found: {}", preset_name);
    }
}

/// Saves current layout as a named preset.
pub fn save_preset(
    preset_name: &str,
    docking_service: &crate::services::flexible_docking_service::FlexibleDockingService,
) {
    let layout = docking_service.adapter.read().get_layout_tree().clone();
    let mut service = crate::services::preset_storage_service::Store::new();

    match service.save_preset(preset_name.to_string(), layout) {
        Ok(()) => {
            tracing::info!("Successfully saved layout preset: {}", preset_name);
        }
        Err(e) => {
            tracing::error!("Failed to save layout preset '{}': {}", preset_name, e);
        }
    }
}

/// Deletes a custom preset from storage.
pub fn delete_preset(preset_name: &str) {
    let mut service = crate::services::preset_storage_service::Store::new();

    match service.delete_preset(preset_name) {
        Ok(deleted) => {
            if deleted {
                tracing::info!("Deleted layout preset: {}", preset_name);
            } else {
                tracing::warn!("Layout preset not found: {}", preset_name);
            }
        }
        Err(e) => {
            tracing::error!("Failed to delete layout preset '{}': {}", preset_name, e);
        }
    }
}

/// Task-focused preset button grid.
#[component]
pub fn TaskPresets(docking_service: FlexibleDockingService) -> Element {
    let mut status = use_signal(String::new);
    let preset_configs = task_preset_button_configs();

    rsx! {
        div {
            class: "task-preset-section",
            "data-testid": "task-layout-presets",
            h5 { "Task Layouts" }
            div {
                class: "preset-buttons task-preset-buttons",
                for config in preset_configs {
                    {
                        let docking_service = docking_service;
                        let preset = config.preset;
                        let testid = config.testid.clone();
                        let label = config.label;
                        let icon = config.icon;
                        let description = config.description;
                        rsx! {
                            button {
                                class: "preset-btn task",
                                title: "{description}",
                                "data-testid": "{testid}",
                                onclick: move |_| {
                                    match load_task_preset(preset, &docking_service) {
                                        Ok(()) => {
                                            status.set(format!("Applied task layout: {label}"));
                                        }
                                        Err(error) => {
                                            status.set(format!("Could not apply task layout: {error}"));
                                        }
                                    }
                                },
                                div { class: "preset-icon", "{icon}" }
                                span { "{label}" }
                            }
                        }
                    }
                }
            }
            if !status().is_empty() {
                div {
                    class: "layout-preset-status",
                    "data-testid": TASK_PRESET_STATUS_TEST_ID,
                    "{status()}"
                }
            }
        }
    }
}

/// Built-in preset button grid.
///
/// Why separate from custom presets: Built-in presets are static and always
/// available, while custom presets require storage operations. Different
/// rendering and interaction patterns warrant separation.
#[component]
pub fn BuiltinPresets(
    docking_service: crate::services::flexible_docking_service::FlexibleDockingService,
) -> Element {
    // Pre-allocate with known capacity for built-in presets.
    let preset_configs: [(&str, &str, &str); BUILTIN_PRESET_COUNT] = [
        ("default", "[+]", "Default"),
        ("focus", "[ ]", "Focus Mode"),
        ("split", "[-]", "Split View"),
        ("debug", "[#]", "Debug Layout"),
    ];

    rsx! {
        div {
            class: "preset-buttons",
            "data-testid": "layout-presets",
            for (name, icon, label) in preset_configs {
                {
                    let docking_service = docking_service.clone();
                    rsx! {
                        button {
                            class: "preset-btn",
                            onclick: move |_| {
                                load_preset(name, &docking_service);
                            },
                            div { class: "preset-icon", "{icon}" }
                            span { "{label}" }
                        }
                    }
                }
            }
        }
    }
}

/// Custom preset list with load and delete actions.
#[component]
pub fn CustomPresets(
    docking_service: crate::services::flexible_docking_service::FlexibleDockingService,
) -> Element {
    let storage_service = crate::services::preset_storage_service::Store::new();
    let custom_presets = storage_service.list_preset_infos();

    if custom_presets.is_empty() {
        return rsx! {};
    }

    rsx! {
        div {
            class: "custom-presets-section",
            h5 { "Custom Presets" }
            div {
                class: "preset-buttons custom-preset-buttons",
                for preset in custom_presets {
                    {
                        let preset_name = preset.name.clone();
                        let preset_name_delete = preset.name.clone();
                        let docking_service = docking_service.clone();
                        rsx! {
                            div {
                                key: "{preset_name}",
                                class: "custom-preset-item",
                                button {
                                    class: "preset-btn custom",
                                    onclick: move |_| {
                                        load_preset(&preset_name, &docking_service);
                                    },
                                    div { class: "preset-icon", "*" }
                                    span { "{preset.name}" }
                                }
                                button {
                                    class: "preset-delete-btn",
                                    title: "Delete preset",
                                    onclick: move |_| {
                                        delete_preset(&preset_name_delete);
                                    },
                                    "x"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE_REVIEW_TEST_ID: &str = "task-layout-preset-source-review";
    const LEGACY_DEFAULT_TEST_ID: &str = "task-layout-preset-default";
    const BUILD_TASK_PRESET_NAME: &str = "build";
    const DEFAULT_BUILTIN_PRESET_NAME: &str = "default";

    #[test]
    fn task_preset_button_configs_cover_every_task_layout() {
        let configs = task_preset_button_configs();

        assert_eq!(configs.len(), TaskLayoutPreset::all().len());
        assert!(configs.iter().all(|config| !config.label.is_empty()));
        assert!(configs
            .iter()
            .all(|config| config.testid.starts_with(TASK_PRESET_TEST_ID_PREFIX)));
    }

    #[test]
    fn task_preset_button_configs_include_stable_source_review_selector() {
        let configs = task_preset_button_configs();

        assert!(configs
            .iter()
            .any(|config| config.testid == SOURCE_REVIEW_TEST_ID));
    }

    #[test]
    fn task_preset_button_configs_exclude_legacy_default_selector() {
        let configs = task_preset_button_configs();

        assert!(!configs
            .iter()
            .any(|config| config.testid == LEGACY_DEFAULT_TEST_ID));
    }

    #[test]
    fn stored_preset_route_keeps_task_names_available_for_custom_presets() {
        assert_eq!(
            stored_preset_route(BUILD_TASK_PRESET_NAME),
            StoredPresetRoute::Custom
        );
        assert_eq!(
            stored_preset_route(DEFAULT_BUILTIN_PRESET_NAME),
            StoredPresetRoute::Builtin
        );
    }
}
