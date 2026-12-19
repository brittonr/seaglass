//! Main table component for data display

use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_constants::ui_constants::TRUNCATE_ROW_KEY_LENGTH;
use seaglass_dataframe_model::table_operations::dataframe_column_display_values;
use seaglass_viewmodel::display::domain_types::{FrameHandle, Pipeline, ValidationReport};
use seaglass_viewmodel::display::table_keys;
use seaglass_viewmodel::display::table_logic::public_row_key;
use seaglass_viewmodel::display::table_sort_logic::SortDirection;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::commands::CommandHistory;
use crate::components::error_fallback::ErrorFallback;
use crate::models::DataChannel;

use super::TableSelectionSignals;
use super::header::TableHeader;
use super::row::DataRow;

/// The DataTable component - improved with proper event handling
#[component]
pub fn DataTable(
    df: FrameHandle,
    node_id: String,
    summary: Option<ValidationReport>,
    selection: TableSelectionSignals,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> Element {
    let sort_state: Signal<Option<(u64, SortDirection)>> = use_signal(|| None);

    // For small datasets (<=50 rows), display all rows directly
    // Larger datasets use VirtualDataTable component for efficient rendering
    let table_data = crate::services::node_data_service::extract_table_data_cached(
        df.shared(),
        crate::services::node_data_service::TablePage {
            page: 0,
            page_size: df.shared().height().min(100),
        },
    );
    let cell_highlights = Rc::new(
        summary
            .as_ref()
            .map(|r| r.get_cell_highlights_with_colors())
            .unwrap_or_default(),
    );
    let agg_highlights = summary
        .as_ref()
        .map(|r| r.get_aggregate_row_highlights())
        .unwrap_or_default();
    let state_highlights = global_radio.read().highlighted_rows.clone();
    let (merged_aggregate_highlights, all_affected_rows) =
        merge_highlights(&agg_highlights, &state_highlights);

    rsx! {
        ErrorBoundary {
            handle_error: |_errors: ErrorContext| {
                rsx! { ErrorFallback { panel_name: "Data Table" } }
            },
            div {
                class: "table-container",
                // Handle column hover at the table level
                onmouseleave: move |_| { selection.hovered_col.set(None); },

                table {
                    class: "data-table column-hoverable",
                    "data-testid": "data-table",
                    role: "table",

                    TableHeader {
                        column_names: table_data.column_names.clone(),
                        column_types: table_data.column_types.clone(),
                        column_values: dataframe_column_display_values(df.shared()),
                        node_id: node_id.clone(),
                        selection,
                        sort_state,
                        global_radio,
                        command_history_radio,
                    }
                    TableBody {
                        rows: table_data.rows.clone(),
                        column_names: Rc::new(table_data.column_names.clone()),
                        cell_highlights,
                        aggregate_affected_rows: all_affected_rows,
                        aggregate_row_highlights: merged_aggregate_highlights,
                        selection,
                    }
                }
            }
        }
    }
}

/// Merge aggregate row highlights from validation reports with dynamically highlighted rows.
///
/// Combines validation-based highlights with pipeline state highlights, preserving
/// validation messages while allowing dynamic highlights to fill in missing colors.
/// Returns the merged highlights map and a set of all affected row keys.
fn merge_highlights(
    aggregate_row_highlights: &HashMap<u64, (Vec<String>, Option<String>)>,
    highlighted_rows_from_state: &[(usize, Option<String>)],
) -> (HashMap<u64, (Vec<String>, Option<String>)>, HashSet<u64>) {
    debug_assert!(
        highlighted_rows_from_state
            .iter()
            .all(|(row, _)| *row < usize::MAX)
    );

    let mut merged = aggregate_row_highlights.clone();
    for (row_index, color) in highlighted_rows_from_state.iter() {
        let row_key = public_row_key(*row_index);
        match merged.get_mut(&row_key) {
            Some((_msgs, existing_color)) => {
                if existing_color.is_none() && color.is_some() {
                    *existing_color = color.clone();
                }
            }
            None => {
                merged.insert(
                    row_key,
                    (vec!["Dynamically highlighted".to_string()], color.clone()),
                );
            }
        }
    }

    let affected_rows: HashSet<u64> = merged.keys().copied().collect();
    debug_assert_eq!(affected_rows.len(), merged.len());
    (merged, affected_rows)
}

/// Table body component
#[component]
pub fn TableBody(
    rows: Vec<Vec<String>>,
    column_names: Rc<Vec<String>>,
    cell_highlights: Rc<HashMap<(u64, String), (Vec<String>, Option<String>)>>,
    aggregate_affected_rows: HashSet<u64>,
    aggregate_row_highlights: HashMap<u64, (Vec<String>, Option<String>)>,
    selection: TableSelectionSignals,
) -> Element {
    rsx! {
        tbody {
            {rows.iter().enumerate().map(|(row_index, row)| {
                let row_key = public_row_key(row_index);
                let is_affected = aggregate_affected_rows.contains(&row_key);
                let (aggregate_errors, aggregate_color) = aggregate_row_highlights.get(&row_key)
                    .map(|(errors, color)| (Some(errors.clone()), color.clone()))
                    .unwrap_or((None, None));
                rsx! {
                    DataRow {
                        key: "{table_keys::row_key(row_key, row, public_row_key(TRUNCATE_ROW_KEY_LENGTH))}",
                        row_index,
                        row_data: row.clone(),
                        column_names: column_names.clone(),
                        cell_highlights: cell_highlights.clone(),
                        is_aggregate_affected: is_affected,
                        aggregate_color: aggregate_color.clone(),
                        aggregate_errors,
                        selection,
                    }
                }
            })}
        }
    }
}
