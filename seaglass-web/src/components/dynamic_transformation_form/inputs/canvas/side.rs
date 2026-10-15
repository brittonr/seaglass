//! Source and target side shells for visual mapping canvas.

use dioxus::prelude::*;

type FieldPosition = seaglass_viewmodel::display::mapping_display::FieldPosition;

#[component]
pub(super) fn SourceColumn(
    fields: Vec<FieldPosition>,
    mut selected_source: Signal<Option<String>>,
) -> Element {
    rsx! {
        div {
            class: "mapping-column mapping-column-source",
            style: "flex: 1; z-index: 1;",
            div { class: "text-xs text-secondary mb-xs font-medium", "SOURCE" }
            for field in fields.iter() {
                {
                    let field_name = field.name.clone();
                    let is_selected = selected_source.read().as_deref() == Some(&field_name);
                    let indicator = if field.is_mapped { "mapping-field-indicator mapped" } else { "mapping-field-indicator" };
                    let row = if is_selected { "mapping-field-row selected" } else { "mapping-field-row" };

                    rsx! {
                        div {
                            key: "src-{field_name}",
                            class: "{row}",
                            "data-testid": "mapping-source-{field_name}",
                            onclick: {
                                let name = field_name.clone();
                                move |_| {
                                    let cur = selected_source.read().clone();
                                    if cur.as_deref() == Some(name.as_str()) {
                                        selected_source.set(None);
                                    } else {
                                        selected_source.set(Some(name.clone()));
                                    }
                                }
                            },
                            span { class: "{indicator}" }
                            span { class: "mapping-field-name text-sm", "{field_name}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub(super) fn TargetColumn(
    fields: Vec<FieldPosition>,
    mut selected_source: Signal<Option<String>>,
    mut mappings: Signal<Vec<(String, String)>>,
    on_mapping_change: EventHandler<Vec<(String, String)>>,
) -> Element {
    rsx! {
        div {
            class: "mapping-column mapping-column-target",
            style: "flex: 1; z-index: 1; text-align: right;",
            div { class: "text-xs text-secondary mb-xs font-medium", "TARGET" }
            for field in fields.iter() {
                {
                    let field_name = field.name.clone();
                    let indicator = if field.is_mapped { "mapping-field-indicator mapped" } else { "mapping-field-indicator" };

                    rsx! {
                        div {
                            key: "tgt-{field_name}",
                            class: "mapping-field-row target-row",
                            "data-testid": "mapping-target-{field_name}",
                            onclick: {
                                let name = field_name.clone();
                                move |_| {
                                    let src = selected_source.read().clone();
                                    if let Some(source_name) = src {
                                        let mut current = mappings.read().clone();
                                        current.retain(|(_, target)| target != &name);
                                        current.retain(|(source, _)| source != &source_name);
                                        current.push((source_name, name.clone()));
                                        mappings.set(current.clone());
                                        on_mapping_change.call(current);
                                        selected_source.set(None);
                                    }
                                }
                            },
                            span { class: "mapping-field-name text-sm", "{field_name}" }
                            span { class: "{indicator}" }
                        }
                    }
                }
            }
        }
    }
}
