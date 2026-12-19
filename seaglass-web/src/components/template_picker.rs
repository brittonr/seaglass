//! Template picker component for creating new pipelines from composition templates.
//!
//! Pure component — no platform I/O.
//! Template data comes from the web template service adapter.

use crate::services::template_service::{self, TemplateKind};
use dioxus::prelude::*;
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        reason = "the web composition imports Seaglass UI adapters instead of crossing the boundary into Rats"
    )
)]
use seaglass_ui::components::buttons::{Button, ButtonSize, ButtonVariant};

/// Template picker modal overlay.
///
/// Shows available pipeline templates as clickable cards.
/// Calls `on_select` with the chosen TemplateKind.
#[component]
pub fn TemplatePicker(
    on_select: EventHandler<TemplateKind>,
    on_close: EventHandler<()>,
) -> Element {
    let template_list = template_service::list_templates();

    rsx! {
        div {
            class: "template-picker-backdrop",
            onclick: move |_| on_close.call(()),

            div {
                class: "template-picker-modal",
                "data-testid": "template-picker",
                onclick: move |evt| evt.stop_propagation(),

                div {
                    class: "template-picker-header",
                    h3 { "New Pipeline from Template" }
                    Button {
                        variant: ButtonVariant::Secondary,
                        scale: ButtonSize::Small,
                        class: "template-picker-close",
                        onclick: move |_| on_close.call(()),
                        "×"
                    }
                }

                div {
                    class: "template-picker-grid",
                    for info in template_list.iter() {
                        TemplateCard {
                            key: "{info.name}",
                            name: info.name,
                            description: info.description,
                            kind: info.kind,
                            on_select: move |kind| {
                                on_select.call(kind);
                            },
                        }
                    }
                }
            }
        }
    }
}

/// Individual template card within the picker.
#[component]
fn TemplateCard(
    name: &'static str,
    description: &'static str,
    kind: TemplateKind,
    on_select: EventHandler<TemplateKind>,
) -> Element {
    rsx! {
        div {
            class: "template-card",
            onclick: move |_| on_select.call(kind),

            div {
                class: "template-card-name",
                "{name}"
            }
            div {
                class: "template-card-description",
                "{description}"
            }
        }
    }
}
