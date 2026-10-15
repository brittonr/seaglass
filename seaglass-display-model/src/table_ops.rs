//! Functional core: pure table operations — navigation, copy, search.
//!
//! These functions operate on plain data with no framework or I/O dependencies.
//! Extracted from `KeyboardService` where they were methods that never accessed
//! the service's keybinding state.

use crate::numeric_casts::usize_to_u64;
use seaglass_ui_model::keybindings::KeyboardAction;

const PAGE_STEP: usize = 10;

fn last_index(total: usize) -> Option<usize> {
    total.checked_sub(1)
}

fn next_index(current: usize, total: usize) -> Option<usize> {
    current.checked_add(1).filter(|next| *next < total)
}

fn position_to_u64(row: usize, col: usize) -> (u64, u64) {
    (
        usize_to_u64(row, "table row index"),
        usize_to_u64(col, "table column index"),
    )
}

fn navigate_vertical(
    action: &KeyboardAction,
    current_row: usize,
    current_col: usize,
    total_rows: usize,
) -> Option<(usize, usize)> {
    if action == &KeyboardAction::MoveUp {
        return current_row.checked_sub(1).map(|row| (row, current_col));
    }
    if action == &KeyboardAction::MoveDown {
        return next_index(current_row, total_rows).map(|row| (row, current_col));
    }
    if action == &KeyboardAction::PageUp {
        return Some((current_row.saturating_sub(PAGE_STEP), current_col));
    }
    if action == &KeyboardAction::PageDown {
        return last_index(total_rows).map(|last_row| {
            (
                current_row.saturating_add(PAGE_STEP).min(last_row),
                current_col,
            )
        });
    }
    None
}

fn navigate_horizontal(
    action: &KeyboardAction,
    current_row: usize,
    current_col: usize,
    total_cols: usize,
) -> Option<(usize, usize)> {
    if action == &KeyboardAction::MoveLeft {
        return current_col.checked_sub(1).map(|col| (current_row, col));
    }
    if action == &KeyboardAction::MoveRight {
        return next_index(current_col, total_cols).map(|col| (current_row, col));
    }
    if action == &KeyboardAction::MoveToStart {
        return Some((current_row, 0));
    }
    if action == &KeyboardAction::MoveToEnd {
        return last_index(total_cols).map(|col| (current_row, col));
    }
    None
}

fn navigate_focus(
    action: &KeyboardAction,
    total_rows: usize,
    total_cols: usize,
) -> Option<(usize, usize)> {
    if action == &KeyboardAction::FocusFirstCell {
        return Some((0, 0));
    }
    if action == &KeyboardAction::FocusLastCell {
        return last_index(total_rows).zip(last_index(total_cols));
    }
    None
}

fn copy_selected_cells(
    table_data: &[Vec<String>],
    multiple_selection: &[(usize, usize)],
) -> Option<String> {
    let cell_values: Vec<String> = multiple_selection
        .iter()
        .filter_map(|&(row, col)| {
            table_data
                .get(row)
                .and_then(|record| record.get(col))
                .cloned()
        })
        .collect();
    (!cell_values.is_empty()).then(|| cell_values.join("\t"))
}

fn copy_single_cell(table_data: &[Vec<String>], row: usize, col: usize) -> Option<String> {
    table_data.get(row)?.get(col).cloned()
}

fn copy_cell_content(
    table_data: &[Vec<String>],
    row: Option<usize>,
    col: Option<usize>,
    multiple_selection: &[(usize, usize)],
) -> Option<String> {
    if !multiple_selection.is_empty() {
        return copy_selected_cells(table_data, multiple_selection);
    }

    row.zip(col).and_then(|(selected_row, selected_col)| {
        copy_single_cell(table_data, selected_row, selected_col)
    })
}

fn copy_row_content(table_data: &[Vec<String>], row: Option<usize>) -> Option<String> {
    let row_data = table_data.get(row?)?;
    Some(row_data.join("\t"))
}

fn copy_column_content(table_data: &[Vec<String>], col: Option<usize>) -> Option<String> {
    let column_index = col?;
    let column_data: Vec<String> = table_data
        .iter()
        .filter_map(|row| row.get(column_index).cloned())
        .collect();
    Some(column_data.join("\n"))
}

/// Compute the next (row, col) position for a table navigation action.
/// Returns `None` when the action would go out of bounds or doesn't apply.
pub fn navigate_table(
    action: KeyboardAction,
    current_row: u64,
    current_col: u64,
    total_rows: u64,
    total_cols: u64,
) -> Option<(u64, u64)> {
    let current_row = usize::try_from(current_row).ok()?;
    let current_col = usize::try_from(current_col).ok()?;
    let total_rows = usize::try_from(total_rows).ok()?;
    let total_cols = usize::try_from(total_cols).ok()?;
    if let Some((row, col)) = navigate_vertical(&action, current_row, current_col, total_rows) {
        return Some(position_to_u64(row, col));
    }
    if let Some((row, col)) = navigate_horizontal(&action, current_row, current_col, total_cols) {
        return Some(position_to_u64(row, col));
    }
    navigate_focus(&action, total_rows, total_cols).map(|(row, col)| position_to_u64(row, col))
}

/// Compute the next column index for a header navigation action.
/// Returns `None` when the action doesn't apply or would go out of bounds.
pub fn navigate_header(action: KeyboardAction, current_col: u64, total_cols: u64) -> Option<u64> {
    let current_col = usize::try_from(current_col).ok()?;
    let total_cols = usize::try_from(total_cols).ok()?;
    use KeyboardAction::*;

    match action {
        MoveLeft => current_col
            .checked_sub(1)
            .and_then(|column| u64::try_from(column).ok()),
        MoveRight => {
            next_index(current_col, total_cols).and_then(|column| u64::try_from(column).ok())
        }
        MoveUp | MoveDown | MoveToStart | MoveToEnd | PageUp | PageDown | SelectCell
        | SelectRow | SelectColumn | EscapeSelection | SelectAll | AddToSelection
        | RangeSelection | EnterVisualMode | ExitVisualMode | SelectLine | ExtendLineBelow
        | SelectColumnHelix | SelectWord | ExtendWord | GotoLineStart | GotoLineEnd
        | ToggleSort | ShowTypeMenu | OpenSearch | CloseSearch | NextResult | PreviousResult
        | ClearSearch | CopyCell | CopyRow | CopyColumn | FocusTable | FocusFirstCell
        | FocusLastCell | FocusFirstColumn | FocusLastColumn | NextColumn | PreviousColumn
        | ExportShortcuts | OpenCommandPalette | CustomizeLayout | None => Option::None,
    }
}

/// Build a clipboard string for the requested copy action.
/// Returns `None` when the action doesn't apply or the coordinates are out of bounds.
pub fn copy_table_content(
    action: KeyboardAction,
    table_data: &[Vec<String>],
    row: Option<u64>,
    col: Option<u64>,
    multiple_selection: &[(u64, u64)],
) -> Option<String> {
    let row = row.and_then(|row| usize::try_from(row).ok());
    let col = col.and_then(|col| usize::try_from(col).ok());
    let multiple_selection: Vec<(usize, usize)> = multiple_selection
        .iter()
        .filter_map(|&(row, col)| Some((usize::try_from(row).ok()?, usize::try_from(col).ok()?)))
        .collect();
    if action == KeyboardAction::CopyCell {
        return copy_cell_content(table_data, row, col, &multiple_selection);
    }
    if action == KeyboardAction::CopyRow {
        return copy_row_content(table_data, row);
    }
    if action == KeyboardAction::CopyColumn {
        return copy_column_content(table_data, col);
    }
    None
}

/// Search all cells in `table_data` for `query`, returning (row, col, column_name) triples.
pub fn search_table_data(
    table_data: &[Vec<String>],
    column_names: &[String],
    query: &str,
    case_sensitive: bool,
) -> Vec<(u64, u64, String)> {
    if query.is_empty() {
        return Vec::new();
    }

    let search_query = if case_sensitive {
        query.to_string()
    } else {
        query.to_lowercase()
    };

    let max_match_count: usize = table_data.iter().map(Vec::len).sum();
    let mut results = Vec::with_capacity(max_match_count);

    for (row_index, row) in table_data.iter().enumerate() {
        for (column_index, cell) in row.iter().enumerate() {
            let cell_text = if case_sensitive {
                cell.clone()
            } else {
                cell.to_lowercase()
            };

            if cell_text.contains(&search_query) {
                let column_name = column_names
                    .get(column_index)
                    .cloned()
                    .unwrap_or_else(|| format!("Column {}", column_index.saturating_add(1)));
                results.push((
                    usize_to_u64(row_index, "search result row index"),
                    usize_to_u64(column_index, "search result column index"),
                    column_name,
                ));
            }
        }
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_ROW: u64 = 0;
    const SECOND_ROW: u64 = 1;
    const NAME_COLUMN: u64 = 0;
    const CITY_COLUMN: u64 = 1;
    const OUT_OF_BOUNDS_ROW: u64 = 99;
    const OUT_OF_BOUNDS_COLUMN: u64 = 99;
    const SEARCH_CASE_INSENSITIVE: bool = false;
    const SEARCH_CASE_SENSITIVE: bool = true;

    fn table_rows() -> Vec<Vec<String>> {
        vec![
            vec!["Alice".to_string(), "New York".to_string()],
            vec!["Bob".to_string(), "Boston".to_string()],
        ]
    }

    fn column_names() -> Vec<String> {
        vec!["name".to_string(), "city".to_string()]
    }

    #[test]
    fn searches_backend_neutral_table_rows_with_named_columns() {
        let results = search_table_data(
            &table_rows(),
            &column_names(),
            "ali",
            SEARCH_CASE_INSENSITIVE,
        );

        assert_eq!(results, vec![(FIRST_ROW, NAME_COLUMN, "name".to_string())]);
    }

    #[test]
    fn copies_backend_neutral_multiple_selection() {
        let selection = vec![(FIRST_ROW, NAME_COLUMN), (SECOND_ROW, CITY_COLUMN)];

        let copied = copy_table_content(
            KeyboardAction::CopyCell,
            &table_rows(),
            None,
            None,
            &selection,
        );

        assert_eq!(copied, Some("Alice\tBoston".to_string()));
    }

    #[test]
    fn empty_query_returns_no_search_matches() {
        let results =
            search_table_data(&table_rows(), &column_names(), "", SEARCH_CASE_INSENSITIVE);

        assert!(results.is_empty());
    }

    #[test]
    fn missing_column_names_use_deterministic_fallback() {
        let truncated_column_names = vec!["name".to_string()];
        let results = search_table_data(
            &table_rows(),
            &truncated_column_names,
            "Boston",
            SEARCH_CASE_SENSITIVE,
        );

        assert_eq!(
            results,
            vec![(SECOND_ROW, CITY_COLUMN, "Column 2".to_string())]
        );
    }

    #[test]
    fn copy_selection_ignores_out_of_bounds_cells() {
        let selection = vec![
            (OUT_OF_BOUNDS_ROW, NAME_COLUMN),
            (FIRST_ROW, OUT_OF_BOUNDS_COLUMN),
            (SECOND_ROW, NAME_COLUMN),
        ];

        let copied = copy_table_content(
            KeyboardAction::CopyCell,
            &table_rows(),
            None,
            None,
            &selection,
        );

        assert_eq!(copied, Some("Bob".to_string()));
    }

    #[test]
    fn unsupported_copy_action_returns_none() {
        let copied = copy_table_content(
            KeyboardAction::MoveDown,
            &table_rows(),
            Some(FIRST_ROW),
            Some(NAME_COLUMN),
            &[],
        );

        assert_eq!(copied, None);
    }
}
