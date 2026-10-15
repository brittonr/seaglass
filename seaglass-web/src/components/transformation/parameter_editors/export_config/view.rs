//! Export-config editor rendering helpers.

use dioxus::prelude::*;

const LABEL_MIN_WIDTH: &str = "60px";
const DELIMITER_INPUT_WIDTH: &str = "40px";
const CUSTOM_DELIMITER_MAX_LEN: &str = "1";
const CUSTOM_DELIMITER_PLACEHOLDER: &str = "@";

#[component]
pub(super) fn PathInput(path: Signal<String>, on_save: EventHandler<()>) -> Element {
    let mut path = path;

    rsx! {
        div {
            class: "export-param-row flex items-center gap-sm",
            span { class: "form-label-sm", "File:" }
            input {
                class: "form-input form-input-mono",
                value: "{path}",
                placeholder: "path/to/export.csv",
                oninput: move |e: Event<FormData>| {
                    path.set(e.value());
                    on_save.call(());
                },
            }
        }
    }
}

#[component]
pub(super) fn FormatControls(
    format: Signal<String>,
    overwrite: Signal<bool>,
    on_save: EventHandler<()>,
) -> Element {
    let mut format = format;
    let mut overwrite = overwrite;

    rsx! {
        div { class: "export-controls-row flex items-center gap-md",
            div { class: "flex items-center gap-xs",
                span { class: "form-label-sm", "Format:" }
                select {
                    class: "form-select form-select-sm",
                    value: "{format}",
                    onchange: move |e: Event<FormData>| {
                        format.set(e.value());
                        on_save.call(());
                    },
                    option { value: "csv", "CSV" }
                    option { value: "excel", "Excel" }
                    option { value: "json", "JSON" }
                    option { value: "parquet", "Parquet" }
                    option { value: "xml", "XML" }
                }
            }
            div { class: "flex items-center gap-xs",
                input {
                    r#type: "checkbox",
                    checked: *overwrite.read(),
                    onchange: move |e: Event<FormData>| {
                        overwrite.set(e.checked());
                        on_save.call(());
                    },
                }
                span { class: "form-label-sm", "Overwrite" }
            }
        }
    }
}

#[component]
pub(super) fn DelimiterSection(
    mode: Signal<String>,
    custom: Signal<String>,
    on_save: EventHandler<()>,
) -> Element {
    debug_assert!(mode().len() <= mode().capacity());
    debug_assert!(custom().len() <= custom().capacity());

    let mut mode = mode;
    let mut custom = custom;

    rsx! {
        div {
            class: "export-controls-row",
            style: "{seaglass_viewmodel::display::style_builders::export_config_row_style(seaglass_constants::space::SM_MD, seaglass_constants::space::SM)}",

            span {
                style: "{seaglass_viewmodel::display::style_builders::export_config_label_style(seaglass_constants::font_size::SM_LG, LABEL_MIN_WIDTH)}",
                "Delimiter:"
            }
            select {
                class: "form-select form-select-sm",
                value: "{mode}",
                onchange: move |e: Event<FormData>| {
                    let name = e.value();
                    mode.set(name.clone());
                    if let Some(ch) = super::model::delimiter_name_to_char(&name) {
                        custom.set(ch.to_string());
                    }
                    on_save.call(());
                },
                option { value: "comma", "Comma (,)" }
                option { value: "semicolon", "Semicolon (;)" }
                option { value: "tab", "Tab (\\t)" }
                option { value: "pipe", "Pipe (|)" }
                option { value: "custom", "Custom..." }
            }
            input {
                class: "form-input form-input-sm",
                style: seaglass_viewmodel::display::style_builders::export_delimiter_input_style(
                    seaglass_viewmodel::display::style_builders::ExportDelimiterInputStyle {
                        padding_vertical: seaglass_constants::padding::XS,
                        padding_horizontal: seaglass_constants::padding::SM,
                        font_size: seaglass_constants::font_size::SM_LG,
                        width: DELIMITER_INPUT_WIDTH,
                        margin_left: seaglass_constants::space::SM_MD,
                    }
                ),
                placeholder: CUSTOM_DELIMITER_PLACEHOLDER,
                maxlength: CUSTOM_DELIMITER_MAX_LEN,
                value: custom.read().clone(),
                oninput: move |e| {
                    let ch = e.value();
                    custom.set(ch.clone());
                    mode.set(super::model::delimiter_char_to_name(&ch).to_string());
                },
                onchange: move |e| {
                    if super::model::validate_csv_delimiter(&e.value()) {
                        on_save.call(());
                    }
                },
            }
            span {
                style: "font-size: {seaglass_constants::font_size::SM}; color: var(--color-text-muted);",
                "(char)"
            }
        }
    }
}
