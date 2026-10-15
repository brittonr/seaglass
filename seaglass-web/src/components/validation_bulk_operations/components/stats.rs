//! Stats bar component showing library statistics and actions

use dioxus::prelude::*;
use seaglass_validation_viewmodel::validation_service_types::LibraryStats;

#[derive(Props, Clone, PartialEq)]
pub struct Props {
    pub stats: Option<LibraryStats>,
    pub n: usize,
    pub on_download: EventHandler<()>,
    pub on_load: EventHandler<()>,
    pub on_new_collection: EventHandler<()>,
}

#[component]
pub fn StatsBar(props: Props) -> Element {
    let stats = props.stats.as_ref();
    let n = props.n;

    rsx! {
        div { class: "p-md bg-surface-subtle mb-lg",
            "data-testid": "bulk-stats-bar",
            div { class: "flex items-center justify-between",
                div { class: "flex items-center gap-lg",
                    div { class: "stat",
                        span { class: "stat-value", "{stats.map(|s| s.total_collections).unwrap_or(0)}" }
                        span { class: "stat-label", "Collections" }
                    }
                    div { class: "stat",
                        span { class: "stat-value", "{stats.map(|s| s.total_rules).unwrap_or(0)}" }
                        span { class: "stat-label", "Total Rules" }
                    }
                    div { class: "stat",
                        span { class: "stat-value", "{stats.map(|s| s.total_tags).unwrap_or(0)}" }
                        span { class: "stat-label", "Tags" }
                    }
                    if n > 0 {
                        div { class: "stat",
                            span { class: "stat-value text-primary", "{n}" }
                            span { class: "stat-label", "Current Rules" }
                        }
                    }
                }

                div { class: "flex gap-sm",
                    button {
                        class: "btn btn-sm btn-secondary",
                        onclick: move |_| { props.on_download.call(()); },
                        "📤 Export Rules"
                    }
                    button {
                        class: "btn btn-sm btn-secondary",
                        onclick: move |_| { props.on_load.call(()); },
                        "📥 Import Rules"
                    }
                    button {
                        class: "btn btn-sm btn-primary",
                        onclick: move |_| { props.on_new_collection.call(()); },
                        "➕ New Collection"
                    }
                }
            }
        }
    }
}
