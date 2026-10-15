//! Inline column validation indicator shell.

use dioxus::prelude::*;

#[component]
pub fn ColumnValidationIndicator(
    column_name: String,
    is_protected: bool,
    dependencies: Vec<String>,
) -> Element {
    let mut show_tooltip = use_signal(|| false);

    if !is_protected {
        return rsx! {};
    }

    rsx! {
        div { class: "column-validation-indicator",
            onmouseenter: move |_| { show_tooltip.set(true); },
            onmouseleave: move |_| { show_tooltip.set(false); },
            span { "🔒" }
            if show_tooltip() {
                div { class: "validation-tooltip",
                    div { "This column is used by:" }
                    ul {
                        for dependency in dependencies.iter().take(seaglass_constants::ui_constants::MAX_PATTERN_EXAMPLES) {
                            li { key: "{dependency}", "{dependency}" }
                        }
                        if dependencies.len() > seaglass_constants::ui_constants::MAX_PATTERN_EXAMPLES {
                            li {
                                {format!(
                                    "...and {} more",
                                    super::model::hidden_dependency_count(
                                        super::model::DependencyCounts {
                                            total: dependencies.len(),
                                            visible: seaglass_constants::ui_constants::MAX_PATTERN_EXAMPLES,
                                        },
                                    ),
                                )}
                            }
                        }
                    }
                    div { class: "validation-tooltip-arrow" }
                }
            }
        }
    }
}
