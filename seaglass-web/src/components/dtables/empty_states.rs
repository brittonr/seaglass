//! Empty state components for the data tables view

use crate::components::first_use::{
    first_use_surface_guidance, FirstUseContext, FirstUseSurfaceKind,
};
use dioxus::prelude::*;

const NO_EMPTY_STATE_VALIDATION_ERRORS: u32 = 0;

fn empty_first_use_context(has_loaded_pipeline: bool) -> FirstUseContext {
    FirstUseContext {
        has_loaded_pipeline,
        has_output: false,
        validation_error_count: NO_EMPTY_STATE_VALIDATION_ERRORS,
        is_running: false,
    }
}

/// Component shown when no data is available
#[component]
pub fn NoDataAvailable() -> Element {
    let guidance = first_use_surface_guidance(
        FirstUseSurfaceKind::DataNoData,
        &empty_first_use_context(true),
    );

    rsx! {
        div {
            class: "empty-state",
            "data-testid": "empty-state-no-data",
            div {
                class: "empty-state-content",
                "data-testid": guidance.test_id,
                h3 { "{guidance.title}" }
                p { "{guidance.summary}" }
                p { "Next: {guidance.next_action}" }
                p {
                    class: "empty-state-support-boundary",
                    "{guidance.support_boundary}"
                }
                crate::components::first_use::GuidedFirstUsePanel {}
            }
        }
    }
}

/// Component shown when no node is selected
#[component]
pub fn NoNodeSelected() -> Element {
    let guidance = first_use_surface_guidance(
        FirstUseSurfaceKind::NoNodeSelected,
        &empty_first_use_context(false),
    );

    rsx! {
        div {
            class: "empty-state",
            "data-testid": "empty-state-no-node",
            div {
                class: "empty-state-content empty-state-info",
                "data-testid": guidance.test_id,
                h3 { "{guidance.title}" }
                p { "{guidance.summary}" }
                p { "Primary action: {guidance.primary_action_label}" }
                p { "Next: {guidance.next_action}" }
                p {
                    class: "info-note",
                    "{guidance.support_boundary}"
                }
                crate::components::first_use::GuidedFirstUsePanel {}
            }
        }
    }
}

/// Component shown when selected node is not found
#[component]
pub fn NodeNotFound(node_id: String) -> Element {
    rsx! {
        div {
            class: "alert alert-error",
            "data-testid": "empty-state-node-not-found",
            p { "Node not found: {node_id}" }
        }
    }
}
