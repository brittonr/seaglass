//! Output mode control rendering.

use dioxus::prelude::*;

pub(crate) fn render(args: super::OutputArgs) -> Element {
    debug_assert!((args.output_mode_signal)().len() <= (args.output_mode_signal)().capacity());
    debug_assert!((args.output_column_signal)().len() <= (args.output_column_signal)().capacity());

    let mode = (args.output_mode_signal)();
    let has_error = super::model::has_error(&(args.output_validation_error)());

    rsx! {
        div { class: "output-mode-control mt-3",
            Toggle { mode: mode.clone(), toggle_output_mode: args.toggle_output_mode }
            ColumnInput {
                mode,
                has_error,
                output_column_signal: args.output_column_signal,
                output_validation_error: args.output_validation_error,
                on_output_column_change: args.on_output_column_change,
            }
        }
    }
}

#[component]
fn Toggle(mode: String, toggle_output_mode: EventHandler<MouseEvent>) -> Element {
    debug_assert!(!mode.is_empty());
    debug_assert!(std::mem::align_of_val(&toggle_output_mode) > 0);

    let copy = super::model::output_copy(&mode);
    let icon = icon_for_mode(&mode);

    rsx! {
        div { class: "flex items-center gap-2 mb-2",
            label { class: "text-sm font-medium", "Output Mode:" }
            button { class: copy.button_class, onclick: toggle_output_mode,
                seaglass_ui::components::Icon {
                    icon,
                    dimension_px: seaglass_ui::components::icons::IconSize::Small,
                }
                span { "{copy.label_text}" }
            }
            seaglass_ui::components::Tooltip { tooltip: copy.tooltip,
                div { class: "inline-flex",
                    seaglass_ui::components::Icon {
                        icon: seaglass_ui::components::icons::IconName::Info,
                        dimension_px: seaglass_ui::components::icons::IconSize::Small,
                    }
                }
            }
        }
    }
}

#[component]
fn ColumnInput(
    mode: String,
    has_error: bool,
    output_column_signal: Signal<String>,
    output_validation_error: Signal<String>,
    on_output_column_change: EventHandler<String>,
) -> Element {
    let copy = super::model::output_copy(&mode);

    rsx! {
        div { class: "output-column-input",
            label { class: "block text-sm font-medium mb-1", "Output Column Name" }
            input {
                r#type: "text",
                class: if has_error { "form-input form-input-error" } else { "form-input" },
                value: output_column_signal(),
                placeholder: "Enter column name",
                oninput: move |e| on_output_column_change.call(e.value()),
            }
            div { class: "text-sm text-secondary mt-xs", "{copy.hint}" }
            if has_error {
                div { class: "text--error text-sm mt-xs", "{output_validation_error()}" }
            }
        }
    }
}

fn icon_for_mode(mode: &str) -> seaglass_ui::components::icons::IconName {
    match mode {
        "replace" => seaglass_ui::components::icons::IconName::Refresh,
        "new_column" => seaglass_ui::components::icons::IconName::Add,
        _ => seaglass_ui::components::icons::IconName::Info,
    }
}
