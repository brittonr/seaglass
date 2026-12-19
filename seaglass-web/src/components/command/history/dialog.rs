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

const EXPORT_ROWS: u32 = 20;

/// Export history dialog shell.
#[component]
pub(super) fn View(
    mut show_dialog: Signal<bool>,
    timeline: Vec<crate::commands::CommandEntry>,
) -> Element {
    let dump = use_signal(|| {
        seaglass_viewmodel::display::history_display::format_history_export(&timeline)
    });

    rsx! {
        div {
            class: "dialog-overlay",
            onclick: move |_| { show_dialog.set(false); },

            div {
                class: "dialog",
                onclick: |event| event.stop_propagation(),

                div {
                    class: "dialog-header",
                    h3 { "Export Command History" }
                    Button {
                        variant: ButtonVariant::Secondary,
                        scale: ButtonSize::Small,
                        class: "dialog-close",
                        onclick: move |_| { show_dialog.set(false); },
                        "×"
                    }
                }

                div {
                    class: "dialog-body",
                    TerminalTextarea {
                        class: Some("export-textarea".to_string()),
                        value: Some(dump()),
                        is_readonly: true,
                        rows: EXPORT_ROWS,
                    }
                }

                div {
                    class: "dialog-footer",
                    Button {
                        variant: ButtonVariant::Primary,
                        scale: ButtonSize::Medium,
                        onclick: move |_| {
                            if !crate::services::clipboard_service::copy_to_clipboard(&dump()) {
                                tracing::warn!("Clipboard copy request could not be started");
                            }
                            show_dialog.set(false);
                        },
                        "Copy to Clipboard"
                    }
                    Button {
                        variant: ButtonVariant::Secondary,
                        scale: ButtonSize::Medium,
                        onclick: move |_| { show_dialog.set(false); },
                        "Close"
                    }
                }
            }
        }
    }
}
