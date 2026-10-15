//! Transformation header rendering.

use dioxus::prelude::*;

pub(crate) fn render(args: super::HeaderArgs<'_>) -> Element {
    debug_assert!(!args.type_name.is_empty());
    debug_assert!(!args.type_name.contains('\0'));

    rsx! {
        div { class: "card-header flex justify-between items-center p-2",
            div { class: "flex items-center gap-2",
                span { class: "transformation-type font-medium", "{args.type_name}" }

                if let Some(col) = args.initial_column {
                    span { class: "transformation-column text-sm text-secondary", "({col})" }
                }
            }

            div { class: "transformation-status text-sm",
                span {
                    class: if args.is_enabled { "status-enabled" } else { "status-disabled" },
                    if args.is_enabled { "✓ Enabled" } else { "✗ Disabled" }
                }
            }
        }
    }
}
