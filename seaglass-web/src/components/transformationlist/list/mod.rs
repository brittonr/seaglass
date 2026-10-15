//! Active transformation list section.

mod item;

use dioxus::prelude::*;

type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;
type HistoryRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;
type Transformation = seaglass_types::pipeline::Transformation;

#[derive(Props, Clone, PartialEq)]
pub(super) struct Props {
    pub node_id: String,
    pub node_index: u32,
    pub transformations: Vec<Transformation>,
    pub node_radio: PipelineRadio,
    pub command_history_radio: HistoryRadio,
}

#[component]
pub(super) fn Section(props: Props) -> Element {
    let Ok(count) = u32::try_from(props.transformations.len()) else {
        tracing::error!("Transformation count does not fit in u32");
        return rsx! {};
    };
    rsx! {
        div {
            class: "transformation-list-section compact",
            "data-testid": "transformation-list-section",
            div { class: "transformation-list-header compact", h4 { "Active ({count})" } }
            if props.transformations.is_empty() {
                {empty_state()}
            } else {
                ul {
                    class: "transformation-list",
                    for (index, transformation) in props.transformations.iter().enumerate() {
                        {
                            match u32::try_from(index) {
                                Ok(transformation_index) => {
                                    let item_key = seaglass_viewmodel::display::transformation_helpers::make_key(
                                        &props.node_id,
                                        transformation,
                                    );
                                    rsx! {
                                        item::Item {
                                            node_index: props.node_index,
                                            transformation_index,
                                            item_key: item_key.clone(),
                                            node_radio: props.node_radio,
                                            command_history_radio: props.command_history_radio,
                                            key: "{item_key}"
                                        }
                                    }
                                }
                                Err(_) => {
                                    tracing::error!("Transformation index does not fit in u32");
                                    rsx! {}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn empty_state() -> Element {
    let content = seaglass_viewmodel::display::empty_state_logic::empty_state_content(
        seaglass_viewmodel::display::empty_state_logic::EmptyStateContext::NoTransformations,
    );
    debug_assert!(!content.message.is_empty());
    debug_assert!(content.suggestions.len() <= content.suggestions.capacity());
    rsx! {
        div {
            class: "empty-transformations",
            p { class: "empty-state-message", "{content.message}" }
            div {
                class: "empty-state-suggestions",
                for suggestion in &content.suggestions {
                    div {
                        key: "{suggestion.label}",
                        class: "empty-state-suggestion",
                        span { class: "empty-state-marker", "▸ " }
                        span { class: "empty-state-label", "{suggestion.label}" }
                        span { class: "empty-state-desc", " — {suggestion.description}" }
                    }
                }
            }
        }
    }
}
