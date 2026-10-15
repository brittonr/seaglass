//! Create zone section component.
//!
//! Why a separate module: Extracts the zone creation UI section to keep
//! the main orchestrator focused purely on composition.

use crate::services::flexible_docking_service::FlexibleDockingService;
use dioxus::prelude::*;

use super::zone_actions::CreateZoneSection;

/// Section for creating new zones with informational text.
#[component]
pub fn CreateZoneSectionWrapper(
    selected_zone: Signal<Option<String>>,
    docking_service: FlexibleDockingService,
) -> Element {
    rsx! {
        div {
            class: "create-zone-section",
            "data-testid": "create-zone-section",
            h4 { "Create New Zone" }
            div {
                class: "create-zone-info",
                p { "Select a zone above and choose how to create a new empty zone:" }
            }

            if let Some(zone_id) = selected_zone() {
                CreateZoneSection {
                    zone_id: zone_id,
                    docking_service: docking_service,
                }
            }
        }
    }
}
