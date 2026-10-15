//! Toolbar shell for visual mapping canvas.

use dioxus::prelude::*;

#[component]
pub(super) fn MappingToolbar(
    coverage_text: String,
    selected_source: Option<String>,
    on_auto_map: EventHandler<()>,
) -> Element {
    rsx! {
        div {
            class: "mapping-toolbar panel-header-bar flex items-center gap-sm",
            span {
                "data-testid": "mapping-auto-map-btn",
                seaglass_ui::primitives::TerminalButton {
                    variant: seaglass_ui::primitives::ButtonVariant::Secondary,
                    scale: seaglass_ui::primitives::ButtonSize::Small,
                    onclick: Some(EventHandler::new(move |_| on_auto_map.call(()))),
                    "Auto-map"
                }
            }
            span {
                class: "text-xs text-secondary",
                "data-testid": "mapping-status",
                "{coverage_text}"
            }
            if let Some(ref selected) = selected_source {
                span {
                    class: "text-xs text-accent",
                    "Selected: {selected} → click target"
                }
            }
        }
    }
}
