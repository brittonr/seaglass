//! Helper functions for TransformationList component

use dioxus::prelude::*;

/// Renders empty state message when no node is selected
pub fn render_empty_state(message: &str) -> Element {
    rsx! {
        div {
            class: "transformation-view-empty",
            "data-testid": "transform-helpers",
            div { class: "empty-state-message", "{message}" }
        }
    }
}
