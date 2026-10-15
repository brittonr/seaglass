//! Column header components with type conversion functionality

use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_viewmodel::display::domain_types::Pipeline;
use seaglass_viewmodel::display::table_sort_logic::{
    compute_sort_click, sort_indicator, SortDirection,
};
use tracing::error;

use crate::commands::CommandHistory;
use crate::models::DataChannel;

use super::TableSelectionSignals;

struct TypeConversionRequest<'a> {
    node_id: &'a str,
    column_name: &'a str,
    transformation_type: &'a str,
    format: Option<&'a str>,
}

fn target_type_requires_format(target_type: &str) -> bool {
    matches!(target_type, "Date" | "DateTime")
}

fn default_format_hint(target_type: &str) -> &'static str {
    match target_type {
        "Date" => "%Y-%m-%d",
        "DateTime" => "%Y-%m-%d %H:%M:%S",
        _ => "",
    }
}

fn table_column_index(index: usize) -> Option<u64> {
    match u64::try_from(index) {
        Ok(index) => Some(index),
        Err(_) => {
            error!("Table column index {index} does not fit in u64");
            None
        }
    }
}

/// Table header component
#[component]
pub fn TableHeader(
    column_names: Vec<String>,
    column_types: Vec<String>,
    column_values: Vec<Vec<String>>,
    node_id: String,
    selection: TableSelectionSignals,
    sort_state: Signal<Option<(u64, SortDirection)>>,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> Element {
    rsx! {
        thead {
            tr {
                role: "row",
                th {
                    key: "header-index",
                    class: "index-header",
                    role: "columnheader",
                    scope: "col",
                    "#"
                }
                for (column_index, col) in column_names.iter().enumerate() {
                    ColumnHeader {
                        key: "header-col-{col}",
                        column_index,
                        col_name: col.clone(),
                        col_type: column_types.get(column_index).unwrap_or(&"Unknown".to_string()).clone(),
                        column_values: column_values.get(column_index).cloned().unwrap_or_default(),
                        node_id: node_id.clone(),
                        selection,
                        sort_state,
                        global_radio,
                        command_history_radio,
                    }
                }
            }
        }
    }
}

/// Individual column header component
#[component]
pub fn ColumnHeader(
    column_index: usize,
    col_name: String,
    col_type: String,
    column_values: Vec<String>,
    node_id: String,
    selection: TableSelectionSignals,
    mut sort_state: Signal<Option<(u64, SortDirection)>>,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> Element {
    let is_selected = Some(column_index) == (selection.selected_col)();
    let is_hovered = Some(column_index) == (selection.hovered_col)();
    let show_type_menu = use_signal(|| false);

    let col_test_id = format!("table-header-{}", col_name.to_lowercase().replace(' ', "-"));

    // Compute sort indicator for this column
    let current_sort = sort_state();
    let my_direction = current_sort
        .as_ref()
        .filter(|(col, _)| table_column_index(column_index) == Some(*col))
        .map(|(_, dir)| *dir)
        .unwrap_or(SortDirection::None);
    let indicator = sort_indicator(&my_direction);

    let select_col = move |_| {
        selection.selected_col.set(Some(column_index));
        selection.selected_row.set(None);
    };

    rsx! {
        th {
            class: if is_selected { "column-selected sortable-header" } else { "sortable-header" },
            "data-testid": "{col_test_id}",
            role: "columnheader", scope: "col", tabindex: "0",
            "data-column-hover": if is_hovered { "true" } else { "false" },
            onclick: select_col,
            onmouseenter: move |_| selection.hovered_col.set(Some(column_index)),
            onmouseleave: move |_| selection.hovered_col.set(None),
            onkeydown: move |e| {
                if e.key() == Key::Enter || e.key().to_string() == " " {
                    selection.selected_col.set(Some(column_index)); selection.selected_row.set(None);
                }
            },
            ColumnHeaderContent {
                col_name: col_name.clone(), col_type: col_type.clone(), indicator: indicator.to_string(),
                column_values, column_index, sort_state, show_type_menu, node_id, global_radio, command_history_radio,
            }
        }
    }
}

/// Inner content: column name with sort, type badge, and type conversion menu
#[component]
fn ColumnHeaderContent(
    col_name: String,
    col_type: String,
    indicator: String,
    column_values: Vec<String>,
    column_index: usize,
    mut sort_state: Signal<Option<(u64, SortDirection)>>,
    mut show_type_menu: Signal<bool>,
    node_id: String,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> Element {
    rsx! {
        div { class: "column-header-content flex items-center",
            span { class: "column-name", title: "{col_name}",
                onclick: move |e| {
                    e.stop_propagation();
                    let Some(column_index) = table_column_index(column_index) else {
                        return;
                    };
                    sort_state.set(compute_sort_click(sort_state(), column_index));
                },
                "{col_name}{indicator}"
            }
            button {
                class: "type-badge type-{col_type.to_lowercase()}",
                "data-testid": "column-type-trigger-{col_name.to_lowercase().replace(' ', \"-\")}",
                aria_label: "Column type: {col_type}. Click to convert.",
                onclick: move |e| { e.stop_propagation(); show_type_menu.set(!show_type_menu()); },
                "{col_type}"
            }
        }
        if show_type_menu() {
            TypeConversionMenu {
                current_type: col_type.clone(), column_name: col_name.clone(), column_values: column_values.clone(),
                on_close: move || show_type_menu.set(false),
                on_convert: {
                    let col_name = col_name.clone();
                    let node_id = node_id.clone();
                    move |choice: (String, Option<String>)| {
                        let (tt, format) = choice;
                        apply_type_conversion(
                            TypeConversionRequest {
                                node_id: &node_id,
                                column_name: &col_name,
                                transformation_type: &tt,
                                format: format.as_deref(),
                            },
                            global_radio,
                            command_history_radio,
                        );
                        show_type_menu.set(false);
                    }
                },
            }
        }
    }
}

/// Apply type conversion transformation to a column
fn apply_type_conversion(
    request: TypeConversionRequest<'_>,
    mut global_radio: Radio<Pipeline, DataChannel>,
    mut command_history_radio: Radio<CommandHistory, DataChannel>,
) {
    if let Err(e) = crate::services::column::typing::Handler::apply_type_conversion_with_format(
        crate::services::column::typing::Request {
            node_id: request.node_id,
            column_name: request.column_name,
            target_type: request.transformation_type,
            format: request.format,
        },
        &mut global_radio,
        &mut command_history_radio,
    ) {
        error!("Failed to apply type conversion: {e}");
    }
}

/// Type conversion menu component
#[component]
pub fn TypeConversionMenu(
    current_type: String,
    column_name: String,
    column_values: Vec<String>,
    on_close: EventHandler<()>,
    on_convert: EventHandler<(String, Option<String>)>,
) -> Element {
    // Memoize valid conversions based on current type
    let conversions = use_memo(move || {
        crate::services::column::typing::Handler::get_valid_conversions(&current_type)
    });
    let mut date_format = use_signal(String::new);
    let mut datetime_format = use_signal(String::new);

    rsx! {
        div {
            class: "type-conversion-menu",
            "data-testid": "type-conversion-menu-{column_name.to_lowercase().replace(' ', \"-\")}",
            role: "menu",
            aria_label: "Type conversion options",
            onclick: move |e| { e.stop_propagation(); },

            div {
                class: "menu-header flex items-center",
                h4 { "Convert '{column_name}' to:" }
                button {
                    class: "btn btn-icon btn-sm",
                    aria_label: "Close menu",
                    onclick: move |_| { on_close.call(()); },
                    "×"
                }
            }

            div {
                role: "menuitem",
                for target_type in conversions() {
                    {
                        let is_target_using_format = target_type_requires_format(target_type);
                        let format_value = match target_type {
                            "Date" => date_format(),
                            "DateTime" => datetime_format(),
                            _ => String::new(),
                        };
                        let preview_format = is_target_using_format.then_some(format_value.as_str());
                        let preview = crate::services::column::typing::Handler::preview_type_conversion_with_format(
                            &column_values,
                            target_type,
                            preview_format,
                        );
                        let can_apply = preview.as_ref().map(|preview| preview.can_apply()).unwrap_or(false);
                        let preview_summary = preview
                            .as_ref()
                            .map(|preview| preview.summary(target_type))
                            .unwrap_or_else(|error| format!("Preview unavailable: {error}"));
                        let invalid_examples = preview
                            .as_ref()
                            .map(|preview| preview.invalid_examples_with_rows())
                            .unwrap_or_default();
                        let target_slug = target_type.to_lowercase();
                        rsx! {
                            div {
                                key: "{target_type}",
                                class: if can_apply { "conversion-preview conversion-preview-ok" } else { "conversion-preview conversion-preview-error" },
                                "data-testid": "type-conversion-preview-{column_name.to_lowercase().replace(' ', \"-\")}-{target_slug}",
                                if is_target_using_format {
                                    label {
                                        class: "conversion-format-label",
                                        "data-testid": "type-conversion-format-label-{column_name.to_lowercase().replace(' ', \"-\")}-{target_slug}",
                                        "Parse format"
                                    }
                                    input {
                                        r#type: "text",
                                        class: "conversion-format-input",
                                        "data-testid": "type-conversion-format-{column_name.to_lowercase().replace(' ', \"-\")}-{target_slug}",
                                        value: "{format_value}",
                                        placeholder: "{default_format_hint(target_type)}",
                                        aria_label: "Parse format for {target_type} conversion",
                                        oninput: move |e| match target_type {
                                            "Date" => date_format.set(e.value()),
                                            "DateTime" => datetime_format.set(e.value()),
                                            _ => {}
                                        },
                                    }
                                }
                                button {
                                    class: "conversion-option",
                                    "data-testid": "type-conversion-option-{column_name.to_lowercase().replace(' ', \"-\")}-{target_slug}",
                                    role: "menuitem",
                                    disabled: !can_apply,
                                    title: "{preview_summary}",
                                    onclick: move |_| {
                                        if can_apply {
                                            let format = target_type_requires_format(target_type).then(|| format_value.clone());
                                            on_convert.call((target_type.to_string(), format));
                                        }
                                    },
                                    "-> {target_type}"
                                }
                                div {
                                    class: "conversion-preview-message",
                                    role: "status",
                                    "{preview_summary}"
                                }
                                if !invalid_examples.is_empty() {
                                    div {
                                        class: "conversion-preview-examples",
                                        role: "alert",
                                        "Invalid sample(s): {invalid_examples}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
