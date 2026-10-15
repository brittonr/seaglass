//! Collection grid component for displaying multiple collections

use dioxus::prelude::*;
use seaglass_validation_viewmodel::validation_service_types::RuleCollection;

#[derive(Clone, PartialEq)]
pub struct Actions {
    pub on_click: EventHandler<String>,
    pub on_download: EventHandler<String>,
    pub on_delete: EventHandler<String>,
}

#[derive(Props, Clone, PartialEq)]
pub struct Props {
    pub collections: Vec<RuleCollection>,
    pub actions: Actions,
}

#[component]
pub fn CollectionGrid(props: Props) -> Element {
    rsx! {
        div {
            class: "collection-grid",
            "data-testid": "collection-grid",

            for collection in &props.collections {
                super::CollectionCard {
                    key: "{collection.id}",
                    collection: collection.clone(),
                    actions: super::card::Actions {
                        on_click: props.actions.on_click.clone(),
                        on_download: props.actions.on_download.clone(),
                        on_delete: props.actions.on_delete.clone(),
                    },
                }
            }
        }
    }
}
