use dioxus::prelude::*;
use seaglass_dataframe_model::table_operations::ColumnDataType;

/// Selector section based on operation mode.
#[component]
pub(super) fn Section(
    operation_mode: super::model::Mode,
    available_columns: Vec<String>,
    mut selected_columns: Signal<std::collections::HashSet<String>>,
    column_types: std::collections::HashMap<String, ColumnDataType>,
    protected_columns: std::collections::HashSet<String>,
    column_dependencies: std::collections::HashMap<String, Vec<String>>,
) -> Element {
    match operation_mode {
        super::model::Mode::None => rsx! {
            div {
                class: "text-center p-xl text-secondary",
                "Select an operation above to manage columns"
            }
        },
        super::model::Mode::Remove => rsx! {
            crate::components::bulk::column::selector::view::View {
                available_columns: available_columns.clone(),
                selected_columns: (*selected_columns.read()).clone(),
                on_selection_change: move |new_selection| selected_columns.set(new_selection),
                title: "Select columns to remove",
                can_select_all: true,
                protected_columns,
                column_dependencies,
            }
        },
        super::model::Mode::Reorder => rsx! {
            OrderList {
                columns: available_columns.clone(),
                on_reorder: move |new_order: Vec<String>| {
                    selected_columns.set(new_order.into_iter().collect());
                },
            }
        },
        super::model::Mode::ConvertType(ref target_type) => rsx! {
            div {
                class: "type-conversion-selector",
                h3 { class: "mb-sm", "Select column to convert to {target_type}" }
                crate::components::bulk::column::selector::view::View {
                    available_columns: seaglass_viewmodel::display::column_panel_logic::get_compatible_columns_for_type(
                        &available_columns,
                        &column_types,
                        target_type,
                    ),
                    selected_columns: (*selected_columns.read()).clone(),
                    on_selection_change: move |new_selection: std::collections::HashSet<String>| {
                        if new_selection.len() <= 1 {
                            selected_columns.set(new_selection);
                        }
                    },
                    title: "Compatible columns",
                    can_select_all: false,
                }
            }
        },
    }
}

/// Reorderable list component.
#[component]
fn OrderList(columns: Vec<String>, on_reorder: EventHandler<Vec<String>>) -> Element {
    debug_assert!(columns.iter().all(|name| !name.is_empty()));
    debug_assert_eq!(
        columns.len(),
        columns
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
    );

    let mut order = use_signal(|| columns.clone());

    let current_order = use_memo(move || order());
    use_effect(move || {
        on_reorder.call(current_order());
    });

    rsx! {
        div {
            class: "reorderable-columns overflow-y-auto",
            style: "{seaglass_viewmodel::display::style_builders::panel_content_style()}",

            h3 { class: "mb-sm", "Drag to reorder columns" }

            for (index, name) in order().iter().enumerate() {
                div {
                    key: "{name}",
                    class: "column-item draggable flex items-center justify-between p-sm my-xs bg-secondary border cursor-move",

                    span { "{name}" }

                    div {
                        class: "reorder-buttons",
                        button {
                            class: "btn btn-secondary btn-sm",
                            disabled: index == 0,
                            onclick: move |_| {
                                let mut current = order.write();
                                if index > 0 {
                                    current.swap(index, index.saturating_sub(1));
                                }
                            },
                            "↑"
                        }
                        button {
                            class: "btn btn-secondary btn-sm",
                            disabled: index == order().len().saturating_sub(1),
                            onclick: move |_| {
                                let mut current = order.write();
                                let next = index.saturating_add(1);
                                if next < current.len() {
                                    current.swap(index, next);
                                }
                            },
                            "↓"
                        }
                    }
                }
            }
        }
    }
}
