//! Layout presets section component.
//!
//! Why a separate module: Extracts the presets UI section (built-in presets,
//! save button, custom presets) to keep the main orchestrator under 70 lines.

use crate::services::flexible_docking_service::FlexibleDockingService;
use dioxus::prelude::*;

use super::layout_presets::{BuiltinPresets, CustomPresets, TaskPresets};

/// Complete presets section with built-in presets, save button, and custom presets.
#[component]
pub fn LayoutPresetsSection(
    docking_service: FlexibleDockingService,
    show_preset_dialog: Signal<bool>,
) -> Element {
    rsx! {
        div {
            class: "layout-presets-section",
            "data-testid": "layout-presets-section",
            h4 { "Layout Presets" }

            TaskPresets { docking_service: docking_service }

            h5 { "General Presets" }
            BuiltinPresets { docking_service: docking_service }

            button {
                class: "btn btn-secondary",
                onclick: move |_| { show_preset_dialog.set(true); },
                "Save Current Layout"
            }

            CustomPresets { docking_service: docking_service }
        }
    }
}
