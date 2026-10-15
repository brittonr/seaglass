//! Imperative shell: zone action components for layout manipulation.
//!
//! Why a separate module: Zone actions (split, remove, create) are logically
//! distinct from tree visualization and preset management. Isolating them
//! enables focused testing and clearer responsibility boundaries.

use crate::services::flexible_docking_service::FlexibleDockingService;
use dioxus::prelude::*;
use docking_layout::flexible_layout::SplitDirection;

/// Splits a zone in the specified direction.
///
/// Why 0.5 ratio: Equal splits are the most common use case and provide
/// predictable behavior. Users can resize after splitting if needed.
fn split_zone(zone_id: &str, direction: SplitDirection, docking_service: &FlexibleDockingService) {
    let mut service = *docking_service;

    if let Err(e) = service.split_zone(zone_id, direction, 0.5) {
        tracing::error!("Failed to split zone: {}", e);
    }
}

/// Zone removal — not yet implemented in flexible layout.
fn remove_zone(_zone_id: &str, _docking_service: &FlexibleDockingService) {
    tracing::warn!("Zone removal not yet implemented in flexible layout system");
}

/// Creates an empty zone adjacent to the specified parent zone.
fn create_empty_zone(
    parent_zone_id: &str,
    direction: SplitDirection,
    docking_service: &FlexibleDockingService,
) {
    let mut service = *docking_service;

    match service.create_zone(parent_zone_id, direction, 0.5, false) {
        Ok(new_zone_id) => {
            tracing::info!("Created new empty zone: {}", new_zone_id);
        }
        Err(e) => {
            tracing::error!("Failed to create zone: {}", e);
        }
    }
}

/// Zone manipulation action buttons for a selected zone.
///
/// Why separate from create zone: Split actions modify existing zones,
/// while create actions add new zones. Different mental models for users.
#[component]
pub fn ZoneActions(
    zone_id: String,
    docking_service: FlexibleDockingService,
    on_zone_removed: EventHandler<()>,
) -> Element {
    let zone_id_h = zone_id.clone();
    let zone_id_v = zone_id.clone();
    let zone_id_r = zone_id.clone();
    let docking_service_h = docking_service;
    let docking_service_v = docking_service;
    let docking_service_r = docking_service;

    rsx! {
        div {
            class: "zone-actions",
            "data-testid": "zone-actions",
            h4 { "Zone Actions: {zone_id}" }

            button {
                class: "btn btn-primary",
                onclick: move |_| {
                    split_zone(&zone_id_h, SplitDirection::Horizontal, &docking_service_h);
                },
                "Split Horizontal"
            }

            button {
                class: "btn btn-primary",
                onclick: move |_| {
                    split_zone(&zone_id_v, SplitDirection::Vertical, &docking_service_v);
                },
                "Split Vertical"
            }

            button {
                class: "btn btn-danger",
                onclick: move |_| {
                    remove_zone(&zone_id_r, &docking_service_r);
                    on_zone_removed.call(());
                },
                "Remove Zone"
            }
        }
    }
}

/// Section for creating new empty zones adjacent to a selected zone.
#[component]
pub fn CreateZoneSection(zone_id: String, docking_service: FlexibleDockingService) -> Element {
    let zone_id_h = zone_id.clone();
    let zone_id_v = zone_id.clone();
    let docking_service_h = docking_service;
    let docking_service_v = docking_service;

    rsx! {
        div {
            class: "create-zone-buttons",

            button {
                class: "btn btn-secondary",
                onclick: move |_| {
                    create_empty_zone(&zone_id_h, SplitDirection::Horizontal, &docking_service_h);
                },
                "+ Create Horizontal"
            }

            button {
                class: "btn btn-secondary",
                onclick: move |_| {
                    create_empty_zone(&zone_id_v, SplitDirection::Vertical, &docking_service_v);
                },
                "+ Create Vertical"
            }
        }
    }
}
