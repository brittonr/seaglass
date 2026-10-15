use dioxus::prelude::*;

mod model;
mod pipeline;
mod tooltip;

#[component]
pub fn PipelineValidationSummary(summaries: Vec<(String, model::Report)>) -> Element {
    rsx! { pipeline::Summary { summaries } }
}

#[derive(Props, Clone, PartialEq)]
pub struct Props {
    pub node: model::Node,
    pub summary: Option<model::Report>,

    /// Optional test ID for E2E testing.
    #[props(default)]
    pub testid: Option<&'static str>,
}

/// Component that displays validation status for a node.
#[component]
pub fn ValidationStatus(props: Props) -> Element {
    let mut show_tooltip = use_signal(|| false);
    let summary_ref = props.summary.as_ref();
    let Some(badge) = model::badge(&props.node, summary_ref) else {
        return rsx! {};
    };

    let has_details = show_tooltip() && (badge.error_count > 0 || badge.warning_count > 0);

    rsx! {
        div {
            class: "validation-status validation-badge {badge.css_class}",
            "data-testid": props.testid.unwrap_or_default(),
            title: "{badge.tooltip_text}",
            onmouseenter: move |_| { show_tooltip.set(true); },
            onmouseleave: move |_| { show_tooltip.set(false); },

            span { "{badge.icon}" }
            span { "{badge.display_label}" }

            if let Some(summary) = summary_ref.filter(|_| has_details) {
                tooltip::Content {
                    summary: summary.clone(),
                }
            }
        }
    }
}
