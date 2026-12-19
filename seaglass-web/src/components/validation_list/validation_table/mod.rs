//! Validation table component for displaying and managing validations.

use dioxus::prelude::*;

mod handlers;
mod model;
mod view;

#[derive(Props, Clone, PartialEq)]
pub struct Props {
    /// The node ID for these validations.
    pub node_id: String,
}

#[component]
pub fn ValidationTable(props: Props) -> Element {
    let editing_index = use_signal(|| None::<usize>);
    let mut collapsed_set = use_signal(std::collections::HashSet::<usize>::new);
    let mut needs_default_collapse = use_signal(|| true);
    let severity_filter = use_signal(|| model::SeverityFilter::All);
    let pipeline_radio = dioxus_radio::hooks::use_radio::<model::PipelineData, model::Channel>(
        model::Channel::NodeCreated,
    );
    let history_radio = dioxus_radio::hooks::use_radio::<model::History, model::Channel>(
        model::Channel::AppHistory,
    );

    let node_id = props.node_id.clone();
    let (rules, node_dirty) = node_rules(&pipeline_radio, &node_id);

    if needs_default_collapse() {
        if let Some(collapsed_tail) = model::default_collapsed_indices(rules.len()) {
            collapsed_set.set(collapsed_tail.collect());
        }
        needs_default_collapse.set(false);
    }

    let rules_len = rules.len();
    let handlers = handlers::create(handlers::CreateArgs {
        node_id: node_id.clone(),
        rules_len,
        pipeline_radio,
        history_radio,
        editing_index,
    });
    let on_toggle_collapse = EventHandler::new(move |index: usize| {
        let set = model::toggle_index(collapsed_set(), index);
        collapsed_set.set(set);
    });
    let filtered = model::filter_rules(&rules, severity_filter());

    rsx! {
        div {
            class: "validation-table-container",
            "data-testid": "validation-table",
            key: "{node_id}-{rules_len}-{node_dirty}",
            if rules.is_empty() {
                div { class: "empty-validations text-center-container text--warning",
                    "No validation rules defined yet. Add one using the form above."
                }
            } else {
                view::FilterBar { current: severity_filter(), severity_filter }
                view::Body {
                    filtered,
                    rules_len,
                    collapsed_set,
                    on_toggle_collapse,
                    handlers,
                }
            }
        }
        if let Some(edit_idx) = editing_index() {
            view::EditSection {
                node_id: node_id.clone(),
                edit_idx,
                rules,
                editing_index,
                pipeline_radio,
                history_radio,
            }
        }
    }
}

fn node_rules(
    pipeline_radio: &dioxus_radio::prelude::Radio<model::PipelineData, model::Channel>,
    node_id: &str,
) -> (Vec<model::Rule>, bool) {
    debug_assert_ne!(node_id.len(), 0);
    let pipeline = pipeline_radio.read();
    if let Some(node) = pipeline.pipeline.iter().find(|node| node.id == node_id) {
        return (node.validations.clone(), node.dirty);
    }
    tracing::error!("ValidationTable: Node {node_id} NOT FOUND in pipeline!");
    (Vec::new(), false)
}
