//! Collection card component for displaying rule collections

use dioxus::prelude::*;
use seaglass_validation_viewmodel::validation_service_types::RuleCollection;

#[derive(Clone, PartialEq)]
pub struct Actions {
    pub on_click: EventHandler<String>,
    pub on_download: EventHandler<String>,
    pub on_delete: EventHandler<String>,
}

#[derive(Clone, PartialEq)]
struct HeaderActions {
    on_download: EventHandler<MouseEvent>,
    on_delete: EventHandler<MouseEvent>,
}

#[derive(Props, Clone, PartialEq)]
pub struct Props {
    pub collection: RuleCollection,
    pub actions: Actions,
}

#[component]
pub fn CollectionCard(props: Props) -> Element {
    let collection = props.collection.clone();
    let collection_id = collection.id.clone();
    let id_for_download = collection.id.clone();
    let id_for_delete = collection.id.clone();

    rsx! {
        seaglass_ui::components::Card {
            variant: seaglass_ui::components::CardVariant::Default,
            is_hoverable: true,
            is_clickable: true,
            testid: Some("bulk-collection-card"),
            onclick: move |_| { props.actions.on_click.call(collection_id.clone()); },

            seaglass_ui::components::CardHeader {
                Header {
                    name: collection.name.clone(),
                    actions: HeaderActions {
                        on_download: EventHandler::new(move |e: MouseEvent| {
                            e.stop_propagation();
                            props.actions.on_download.call(id_for_download.clone());
                        }),
                        on_delete: EventHandler::new(move |e: MouseEvent| {
                            e.stop_propagation();
                            props.actions.on_delete.call(id_for_delete.clone());
                        }),
                    },
                }
            }

            seaglass_ui::components::CardBody {
                seaglass_ui::components::Stack {
                    direction: seaglass_ui::components::StackDirection::Vertical,
                    spacing: seaglass_ui::components::StackSpacing::Medium,

                    div { class: "flex items-center gap-md",
                        seaglass_ui::components::Badge {
                            variant: seaglass_ui::components::BadgeVariant::Info,
                            "📋 {collection.rule_count} rules"
                        }
                    }

                    if let Some(description) = &collection.description {
                        p { class: "text-xs text-secondary m-0",
                            "{description}"
                        }
                    }
                }
            }

            if !collection.tags.is_empty() {
                seaglass_ui::components::CardFooter {
                    seaglass_ui::components::Stack {
                        direction: seaglass_ui::components::StackDirection::Horizontal,
                        spacing: seaglass_ui::components::StackSpacing::Small,
                        should_wrap: true,

                        for tag in &collection.tags {
                            seaglass_ui::components::Badge {
                                key: "{tag}",
                                variant: seaglass_ui::components::BadgeVariant::Secondary,
                                scale: seaglass_ui::components::BadgeSize::Small,
                                "{tag}"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Header section with collection name and action buttons.
#[component]
fn Header(name: String, actions: HeaderActions) -> Element {
    let on_download = actions.on_download;
    let on_delete = actions.on_delete;

    rsx! {
        seaglass_ui::components::Stack {
            direction: seaglass_ui::components::StackDirection::Horizontal,
            spacing: seaglass_ui::components::StackSpacing::Between,
            align_items: "start",

            h4 { class: "text-lg text-primary m-0", "{name}" }

            seaglass_ui::components::Stack {
                direction: seaglass_ui::components::StackDirection::Horizontal,
                spacing: seaglass_ui::components::StackSpacing::Small,

                seaglass_ui::components::IconButton {
                    icon: "📤",
                    variant: seaglass_ui::components::ButtonVariant::Secondary,
                    scale: seaglass_ui::components::ButtonSize::Small,
                    tooltip: "Export collection",
                    onclick: move |e: MouseEvent| on_download.call(e),
                }
                seaglass_ui::components::IconButton {
                    icon: "🗑️",
                    variant: seaglass_ui::components::ButtonVariant::Error,
                    scale: seaglass_ui::components::ButtonSize::Small,
                    tooltip: "Delete collection",
                    onclick: move |e: MouseEvent| on_delete.call(e),
                }
            }
        }
    }
}
