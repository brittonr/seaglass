use dioxus::prelude::*;

/// Execute button (hidden when no operation selected).
#[component]
pub(super) fn Execute(
    operation_mode: Signal<super::model::Mode>,
    selected_columns: Signal<std::collections::HashSet<String>>,
    execute_operation: EventHandler<MouseEvent>,
) -> Element {
    if matches!(*operation_mode.read(), super::model::Mode::None) {
        return rsx! {};
    }
    rsx! {
        div { class: "execute-section mt-md pt-md border-t",
            button {
                onclick: move |event| execute_operation.call(event),
                disabled: !super::model::can_execute(&selected_columns.read(), &operation_mode.read()),
                class: "btn btn-primary w-full",
                "Apply {seaglass_viewmodel::display::column_panel_logic::format_operation_name(&operation_mode.read())}"
            }
        }
    }
}

/// Operation selection buttons.
#[component]
pub(super) fn Selector(
    mut operation_mode: Signal<super::model::Mode>,
    mut selected_columns: Signal<std::collections::HashSet<String>>,
    available_columns: Vec<String>,
) -> Element {
    rsx! {
        div {
            class: "operation-selection mb-md",
            h4 { class: "mb-sm", "Select Operation:" }
            div {
                class: "operation-buttons flex flex-wrap gap-sm",

                button {
                    onclick: move |_| {
                        operation_mode.set(super::model::Mode::Remove);
                        selected_columns.set(std::collections::HashSet::new());
                    },
                    class: if matches!(*operation_mode.read(), super::model::Mode::Remove) {
                        "btn btn-sm btn-primary"
                    } else {
                        "btn btn-sm btn-secondary"
                    },
                    "Remove Columns"
                }

                button {
                    onclick: {
                        let available = available_columns.clone();
                        move |_| {
                            operation_mode.set(super::model::Mode::Reorder);
                            selected_columns.set(available.clone().into_iter().collect());
                        }
                    },
                    class: if matches!(*operation_mode.read(), super::model::Mode::Reorder) {
                        "btn btn-sm btn-primary"
                    } else {
                        "btn btn-sm btn-secondary"
                    },
                    "Reorder Columns"
                }

                for (target_type, label) in seaglass_viewmodel::display::column_panel_logic::get_type_conversion_options() {
                    button {
                        key: "{target_type}",
                        onclick: {
                            let target = target_type.clone();
                            move |_| {
                                operation_mode.set(super::model::Mode::ConvertType(target.clone()));
                                selected_columns.set(std::collections::HashSet::new());
                            }
                        },
                        class: if matches!(*operation_mode.read(), super::model::Mode::ConvertType(ref active) if active == &target_type) {
                            "btn btn-sm btn-primary"
                        } else {
                            "btn btn-sm btn-secondary"
                        },
                        "{label}"
                    }
                }
            }
        }
    }
}
