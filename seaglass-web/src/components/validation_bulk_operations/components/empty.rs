//! Empty state component for when no collections exist

use dioxus::prelude::*;

#[derive(Props, Clone, PartialEq)]
pub struct Props {
    pub n: usize,
}

#[component]
pub fn EmptyState(props: Props) -> Element {
    let n = props.n;

    rsx! {
        div { class: "empty-state text-center py-xl",
            "data-testid": "bulk-empty-state",
            div { class: "text-6xl mb-md", "📚" }
            h3 { class: "text-xl mb-sm", "No Rule Collections Yet" }
            p { class: "text-secondary mb-md",
                "Create collections to organize and share your validation rules"
            }
            if n > 0 {
                p { class: "text-sm text-secondary",
                    "You have {n} rules ready to be organized"
                }
            }
        }
    }
}
