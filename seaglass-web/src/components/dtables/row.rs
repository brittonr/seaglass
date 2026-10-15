//! Row and cell components for data tables

use dioxus::prelude::*;
use seaglass_viewmodel::display::table_logic::{classify_validation_severity, public_row_key};
use seaglass_viewmodel::display::ui_display_helpers::hex_to_rgba_bg;
use std::collections::HashMap;
use std::rc::Rc;

use super::TableSelectionSignals;

#[derive(Clone, Copy)]
struct RowClassFlags {
    is_selected: bool,
    is_aggregate: bool,
}

#[derive(Clone, Copy)]
struct CellClassFlags {
    is_selected: bool,
    has_error: bool,
}

/// Individual data row component
#[component]
pub fn DataRow(
    row_index: usize,
    row_data: Vec<String>,
    column_names: Rc<Vec<String>>,
    cell_highlights: Rc<HashMap<(u64, String), (Vec<String>, Option<String>)>>,
    is_aggregate_affected: bool,
    aggregate_color: Option<String>,
    aggregate_errors: Option<Vec<String>>,
    selection: TableSelectionSignals,
) -> Element {
    let row_key = public_row_key(row_index);
    let is_selected = Some(row_index) == (selection.selected_row)();

    let row_class = build_row_class(RowClassFlags {
        is_selected,
        is_aggregate: is_aggregate_affected,
    });

    rsx! {
        tr {
            class: row_class,
            "data-testid": "table-row-{row_index}",
            role: "row",
            onclick: move |_| {
                selection.selected_row.set(Some(row_index));
                selection.selected_col.set(None);
            },

            RowNumberCell { row_index, is_aggregate_affected, aggregate_errors: aggregate_errors.clone() }

            {row_data.iter().enumerate().map(|(ci, cell)| {
                let col_name = column_names.get(ci).cloned().unwrap_or_default();
                let (mut ve, mut vc) = cell_highlights.get(&(row_key, col_name.clone()))
                    .map(|(msgs, c)| (Some(msgs.clone()), c.clone())).unwrap_or((None, None));
                if is_aggregate_affected {
                    if ve.is_none() { ve = aggregate_errors.clone(); }
                    if vc.is_none() { vc = aggregate_color.clone(); }
                }
                rsx! {
                    DataCell {
                        key: "cell-{col_name}", column_index: ci, cell_value: cell.clone(),
                        validation_errors: ve, validation_color: vc,
                        selection,
                    }
                }
            })}
        }
    }
}

fn build_row_class(flags: RowClassFlags) -> String {
    let mut c = vec![];
    if flags.is_selected {
        c.push("row-selected");
    }
    if flags.is_aggregate {
        c.push("aggregate-affected-row");
        if !flags.is_selected {
            c.push("table__row--error");
        }
    }
    c.join(" ")
}

#[component]
fn RowNumberCell(
    row_index: usize,
    is_aggregate_affected: bool,
    aggregate_errors: Option<Vec<String>>,
) -> Element {
    let title = aggregate_errors
        .as_ref()
        .map(|errors| {
            if errors.len() == 1 {
                format!("Aggregate Validation:\n{}", errors[0])
            } else {
                format!(
                    "Aggregate Validations ({}):\n{}",
                    errors.len(),
                    errors.join("\n")
                )
            }
        })
        .unwrap_or_default();
    rsx! {
        th {
            key: "row-num-{row_index}",
            class: if is_aggregate_affected { "row-index relative" } else { "row-index" },
            role: "rowheader", scope: "row", title: "{title}",
            "{row_index.saturating_add(1)}"
            if is_aggregate_affected {
                span {
                    class: "validation-indicator-right text--error",
                    style: "background-color: var(--color-error);",
                    title: "This row is part of an aggregate validation error",
                }
            }
        }
    }
}

/// Individual data cell component
#[component]
pub fn DataCell(
    column_index: usize,
    cell_value: String,
    validation_errors: Option<Vec<String>>,
    validation_color: Option<String>,
    selection: TableSelectionSignals,
) -> Element {
    let is_column_selected = Some(column_index) == (selection.selected_col)();
    let is_column_hovered = Some(column_index) == (selection.hovered_col)();
    let has_error = validation_errors.is_some();

    let class_str = build_cell_classes(
        CellClassFlags {
            is_selected: is_column_selected,
            has_error,
        },
        validation_color.as_deref(),
    );
    let error_tooltip = validation_errors
        .as_ref()
        .map(|e| e.join("; "))
        .unwrap_or_default();
    let inline_style = build_cell_style(has_error, validation_color.as_deref());

    rsx! {
        td {
            class: class_str,
            style: inline_style,
            role: "cell",
            tabindex: "-1",
            title: if has_error { error_tooltip.clone() } else { cell_value.clone() },
            "data-column-hover": if is_column_hovered { "true" } else { "false" },

            onclick: move |e| {
                e.stop_propagation();
                selection.selected_col.set(Some(column_index));
                selection.selected_row.set(None);
            },
            onmouseenter: move |_| { selection.hovered_col.set(Some(column_index)); },
            onmouseleave: move |_| { selection.hovered_col.set(None); },

            "{cell_value}"

            // Add error indicator if there are validation errors
            if has_error {
                span { class: "validation-indicator", aria_label: "Validation error" }
            }
        }
    }
}

/// Pure: build CSS class string for a data cell
fn build_cell_classes(flags: CellClassFlags, color: Option<&str>) -> String {
    let mut classes = vec![];
    if flags.is_selected {
        classes.push("cell-selected");
    }
    if flags.has_error {
        classes.push("cell-affected");
        classes.push(classify_validation_severity(color));
    }
    classes.join(" ")
}

/// Pure: build inline style for validation-highlighted cells
fn build_cell_style(has_error: bool, color: Option<&str>) -> String {
    match (has_error, color) {
        (true, Some(c)) => {
            let bg = hex_to_rgba_bg(c);
            format!("background-color: {bg}; border-left: 3px solid {c};")
        }
        _ => String::new(),
    }
}
