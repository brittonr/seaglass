//! Status message component for operation feedback

use dioxus::prelude::*;

#[derive(Props, Clone, PartialEq)]
pub struct Props {
    pub message: Option<String>,
}

#[component]
pub fn StatusMessage(props: Props) -> Element {
    match &props.message {
        Some(message) => rsx! {
            div {
                class: if message.starts_with("❌") { "status-message error" } else { "status-message success" },
                "data-testid": "bulk-status-message",
                "{message}"
            }
        },
        None => rsx! {},
    }
}
