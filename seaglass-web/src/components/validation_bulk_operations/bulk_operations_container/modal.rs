//! Bulk operations main modal rendering.

use dioxus::prelude::*;

#[derive(Clone)]
pub(super) struct Args {
    pub rule_count: usize,
    pub collections: Vec<super::model::Collection>,
    pub library_stats: Option<super::model::Stats>,
    pub operation_status: Option<String>,
    pub on_close: EventHandler<()>,
    pub on_download: EventHandler<super::model::ExportFormat>,
    pub on_load: EventHandler<()>,
    pub on_new_collection: EventHandler<()>,
}

pub(super) fn render(args: Args) -> Element {
    let Args {
        rule_count,
        collections,
        library_stats,
        operation_status,
        on_close,
        on_download,
        on_load,
        on_new_collection,
    } = args;
    debug_assert!(collections
        .iter()
        .all(|collection| !collection.id.is_empty()));
    debug_assert!(collections
        .iter()
        .all(|collection| !collection.name.is_empty()));
    let has_collections = !collections.is_empty();

    rsx! {
        div { class: "modal flex items-center justify-center",
            "data-testid": "bulk-operations",
            div { class: "modal-content bulk-operations-modal",
                Header { on_close }
                super::super::components::StatsBar {
                    stats: library_stats,
                    n: rule_count,
                    on_download: move |_| on_download.call(super::model::ExportFormat::Nickel),
                    on_load,
                    on_new_collection,
                }
                div { class: "flex-1 p-lg overflow-y-auto",
                    if has_collections {
                        super::super::components::CollectionGrid {
                            collections,
                            actions: super::super::components::grid::Actions {
                                on_click: EventHandler::new(move |_id| {}),
                                on_download: EventHandler::new(move |_id| {}),
                                on_delete: EventHandler::new(move |_id| {}),
                            },
                        }
                    } else {
                        super::super::components::EmptyState { n: rule_count }
                    }
                }
                super::super::components::StatusMessage { message: operation_status }
            }
        }
    }
}

#[component]
fn Header(on_close: EventHandler<()>) -> Element {
    rsx! {
        div { class: "modal-header",
            div {
                h3 { class: "modal-title", "📚 Bulk Rule Operations" }
                p { class: "modal-subtitle",
                    "Manage rule collections, batch import/export, and team collaboration"
                }
            }
            button {
                class: "modal-close",
                onclick: move |_| on_close.call(()),
                "✕"
            }
        }
    }
}
