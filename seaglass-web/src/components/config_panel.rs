//! Configuration panel — view and edit app config via Nickel.
//!
//! Shows the merged config as highlighted Nickel and an editable textarea
//! for the user override portion. Apply saves to platform storage and
//! re-evaluates.
//!
//! Component purity: no platform I/O. Delegates save/load to services.

use dioxus::prelude::*;
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        reason = "the web composition imports Seaglass UI adapters instead of crossing the boundary into Rats"
    )
)]
use seaglass_ui::components::buttons::{Button, ButtonSize, ButtonVariant};
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        reason = "the web composition imports the Seaglass textarea adapter instead of crossing the boundary into Rats"
    )
)]
use seaglass_ui::primitives::TerminalTextarea;
use seaglass_viewmodel::display::nickel_highlight::highlight_nickel;

/// Configuration panel — accessible from docking layout.
///
/// `initial_override` is the user's current config override text loaded by the caller.
#[component]
pub fn ConfigPanel(initial_override: String) -> Element {
    let edit_source = use_signal(move || initial_override.clone());
    let apply_feedback = use_signal(|| None::<String>);
    let is_editing = use_signal(|| false);

    // Compute the merged config display
    let merged_display = use_memo(move || {
        let user = edit_source();
        let user_ref = if user.trim().is_empty() {
            None
        } else {
            Some(user.as_str())
        };
        match seaglass_config_nickel::app_config::load_app_config(user_ref) {
            Ok(config) => {
                seaglass_nickel_eval::to_nickel(&config).unwrap_or_else(|e| format!("# Error: {e}"))
            }
            Err(e) => format!("# Config error: {e}"),
        }
    });

    let highlighted_merged = use_memo(move || highlight_nickel(&merged_display()));

    rsx! {
        div {
            class: "config-panel",
            "data-testid": "config-panel",

            div {
                class: "config-panel-header",
                h3 { "⚙ Application Configuration" }
                p {
                    class: "config-panel-hint",
                    "Override defaults by editing below. Empty = use all defaults."
                }
            }

            // Merged config preview
            div {
                class: "config-panel-section",
                h4 { "Merged Config (read-only)" }
                pre {
                    class: "nickel-code config-merged-preview",
                    code {
                        for (idx, span) in highlighted_merged().iter().enumerate() {
                            span {
                                key: "{idx}",
                                class: "{span.kind.css_class()}",
                                "{span.text}"
                            }
                        }
                    }
                }
            }

            // User override editor
            ConfigOverrideEditor {
                edit_source,
                is_editing,
                apply_feedback,
            }
        }
    }
}

/// Editor section for user config overrides with save/cancel and preview.
#[component]
fn ConfigOverrideEditor(
    mut edit_source: Signal<String>,
    mut is_editing: Signal<bool>,
    mut apply_feedback: Signal<Option<String>>,
) -> Element {
    rsx! {
        div {
            class: "config-panel-section",
            h4 { "Your Overrides" }

            if is_editing() {
                TerminalTextarea {
                    class: Some("nickel-edit-textarea".to_string()),
                    value: Some(edit_source()),
                    oninput: move |value| edit_source.set(value),
                }
                div {
                    class: "nickel-preview-actions",
                    Button {
                        variant: ButtonVariant::Primary,
                        scale: ButtonSize::Small,
                        onclick: move |_| {
                            let source = edit_source();
                            let user_ref = if source.trim().is_empty() { None } else { Some(source.as_str()) };
                            match seaglass_config_nickel::app_config::load_app_config(user_ref) {
                                Ok(_) => {
                                    crate::services::app_config_service::save(&source);
                                    is_editing.set(false);
                                    apply_feedback.set(Some("Config saved. Reload to apply theme changes.".to_string()));
                                }
                                Err(e) => apply_feedback.set(Some(format!("Invalid config: {e}"))),
                            }
                        },
                        "✓ Save"
                    }
                    Button {
                        variant: ButtonVariant::Secondary,
                        scale: ButtonSize::Small,
                        onclick: move |_| { is_editing.set(false); apply_feedback.set(None); },
                        "✕ Cancel"
                    }
                }
            } else {
                pre {
                    class: "nickel-code config-user-preview",
                    code {
                        if edit_source().trim().is_empty() {
                            span { class: "ncl-comment", "# No overrides — using defaults" }
                        } else {
                            for (idx, span) in highlight_nickel(&edit_source()).iter().enumerate() {
                                span { key: "{idx}", class: "{span.kind.css_class()}", "{span.text}" }
                            }
                        }
                    }
                }
                Button {
                    variant: ButtonVariant::Secondary,
                    scale: ButtonSize::Small,
                    onclick: move |_| { is_editing.set(true); apply_feedback.set(None); },
                    "✎ Edit"
                }
            }

            if let Some(msg) = apply_feedback() {
                div {
                    class: if msg.starts_with("Invalid") { "nickel-edit-error" } else { "config-panel-success" },
                    "{msg}"
                }
            }
        }
    }
}
