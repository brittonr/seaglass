//! Transformation column editor rendering.

use dioxus::prelude::*;

pub(crate) fn render(args: super::ColumnArgs) -> Element {
    debug_assert_ne!(args.type_name.len(), 0);
    debug_assert!(args.available_columns.len() <= args.available_columns.capacity());

    let has_error = super::model::has_error(&(args.validation_error)());

    rsx! {
        div { class: "transformation-field",
            label { class: "block text-sm font-medium mb-1", "Column" }

            crate::components::column::select::view::View {
                available_columns: args.available_columns,
                value: (args.column_signal)().unwrap_or_default(),
                on_change: args.update_column,
                placeholder: "Select column",
                class: if has_error { "form-input-error" } else { "" },
            }

            if has_error {
                div { class: "text--error text-sm mt-xs", "{(args.validation_error)()}" }
            }
        }
    }
}
