//! Main container component for bulk operations.

use dioxus::prelude::*;

mod create;
mod import;
mod modal;
mod model;

#[derive(Props, Clone, PartialEq)]
pub struct Props {
    pub is_panel_visible: bool,
    pub current_rules: Vec<model::Rule>,
    pub on_close: EventHandler<()>,
    pub on_rules_updated: EventHandler<Vec<model::Rule>>,
}

#[component]
pub fn BulkOperationsContainer(props: Props) -> Element {
    debug_assert!(props.current_rules.len() <= props.current_rules.capacity());
    debug_assert!(model::validate_rules(&props.current_rules));

    let operations = super::hooks::use_collection_library(props.current_rules.clone());
    let state = operations.state.read().clone();

    if !model::should_render(props.is_panel_visible) {
        return rsx! {};
    }

    rsx! {
        {modal::render(modal::Args {
            rule_count: props.current_rules.len(),
            collections: state.collections.clone(),
            library_stats: state.library_stats.clone(),
            operation_status: state.operation_status.clone(),
            on_close: props.on_close.clone(),
            on_download: operations.download_rules,
            on_load: operations.show_import_dialog,
            on_new_collection: operations.show_create_dialog,
        })}
        {render_dialog(
            state.dialog_state,
            props.current_rules.clone(),
            props.on_rules_updated.clone(),
            operations.create_collection,
            operations.hide_dialogs,
        )}
    }
}

fn render_dialog(
    dialog_state: model::Dialog,
    current_rules: Vec<model::Rule>,
    on_load: EventHandler<Vec<model::Rule>>,
    on_create: EventHandler<(String, String, Vec<String>)>,
    on_close: EventHandler<()>,
) -> Element {
    match dialog_state {
        model::Dialog::CreateCollection => rsx! {
            create::Dialog {
                on_create: move |(name, description, tags)| on_create.call((name, description, tags)),
                on_close,
            }
        },
        model::Dialog::ImportRules => rsx! {
            import::Dialog {
                current_rules,
                on_load,
                on_close,
            }
        },
        model::Dialog::None => rsx! {},
    }
}
