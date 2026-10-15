//! Layout customization UI - orchestrates layout management components.
//!
//! Why this architecture: Following Tiger Style's principle of small functions
//! with single responsibility, this module serves as a slim orchestrator that
//! composes specialized sub-components. Each sub-component is under 70 lines.

use crate::services::flexible_docking_service::FlexibleDockingService;
use dioxus::prelude::*;

use super::create_zone_section::CreateZoneSectionWrapper;
use super::layout_history::LayoutHistory;
use super::layout_presets_section::LayoutPresetsSection;
use super::preset_dialog::SavePresetDialog;
use super::tree_section::TreeSection;
use super::zone_actions::ZoneActions;

/// Layout customization panel - composes all layout management UI.
///
/// Why signals for state: Dioxus signals provide reactive state that
/// automatically triggers re-renders. Selected zone and dialog visibility
/// are local UI state that doesn't need to live in the docking service.
#[component]
pub fn LayoutCustomizationPanel(visible: Signal<bool>) -> Element {
    let docking_service = use_context::<FlexibleDockingService>();
    let mut selected_zone = use_signal(|| None::<String>);
    let show_preset_dialog = use_signal(|| false);

    let layout_tree = use_memo(move || docking_service.adapter.read().get_layout_tree().clone());

    if !visible() {
        return rsx! {};
    }

    rsx! {
        div {
            class: "layout-customization-panel",
            "data-testid": "layout-customization",

            PanelHeader { visible: visible }

            TreeSection {
                layout_tree: layout_tree(),
                selected_zone: selected_zone,
            }

            if let Some(zone_id) = selected_zone() {
                ZoneActions {
                    zone_id: zone_id.clone(),
                    docking_service: docking_service,
                    on_zone_removed: move |_| { selected_zone.set(None); }
                }
            }

            CreateZoneSectionWrapper {
                selected_zone: selected_zone,
                docking_service: docking_service,
            }

            LayoutPresetsSection {
                docking_service: docking_service,
                show_preset_dialog: show_preset_dialog,
            }

            LayoutHistory { docking_service: docking_service }

            SavePresetDialog {
                show: show_preset_dialog,
                docking_service: docking_service,
            }
        }
    }
}

/// Panel header with title and close button.
#[component]
fn PanelHeader(visible: Signal<bool>) -> Element {
    rsx! {
        div {
            class: "panel-header",
            h3 { "Layout Customization" }
            button {
                class: "close-btn",
                onclick: move |_| { visible.set(false); },
                "x"
            }
        }
    }
}
