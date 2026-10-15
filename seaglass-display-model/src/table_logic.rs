//! Pure business logic for data table components.
//!
//! Functional core: testable logic extracted from table UI components.
//! Tiger Style: Keep UI logic separate from rendering.

use crate::numeric_casts::{bounded_u64_to_usize, usize_to_u64};
use seaglass_types::pipeline::ValidationErrorRecord;
use seaglass_types::pipeline::ValidationReport;
use std::collections::{HashMap, HashSet};

const VISIBLE_RANGE_BUFFER_SIDE_COUNT: u64 = 2;

/// Merge dynamic row highlights with validation highlights.
///
/// If a row already has highlights from validation report, preserve those messages
/// but update the color if one is provided from dynamic highlighting.
pub fn merge_row_highlights(
    aggregate_row_highlights: &HashMap<u64, (Vec<String>, Option<String>)>,
    highlighted_rows_from_state: &HashMap<u64, Option<String>>,
) -> HashMap<u64, (Vec<String>, Option<String>)> {
    let mut merged = aggregate_row_highlights.clone();

    for (row_index, color) in highlighted_rows_from_state.iter() {
        match merged.get_mut(row_index) {
            Some((_msgs, existing_color)) => {
                // Update color if the dynamic highlight has one and existing doesn't
                if existing_color.is_none() && color.is_some() {
                    *existing_color = color.clone();
                }
                // AIDEV-NOTE: We preserve existing messages, only update color
            }
            None => {
                // Add new entry with dynamic highlight color
                merged.insert(
                    *row_index,
                    (vec!["Dynamically highlighted".to_string()], color.clone()),
                );
            }
        }
    }

    merged
}

/// Get all affected row indices from merged highlights.
pub fn get_affected_rows(highlights: &HashMap<u64, (Vec<String>, Option<String>)>) -> HashSet<u64> {
    highlights.keys().copied().collect()
}

/// Convert a UI row index into the public row-key type used by table highlights.
pub fn public_row_key(row_index: usize) -> u64 {
    match u64::try_from(row_index) {
        Ok(row_key) => row_key,
        Err(_) => u64::MAX,
    }
}

/// Format row data for display, truncating long values.
pub fn truncate_cell_value(value: &str, max_length: u64) -> String {
    let max_length = bounded_u64_to_usize(max_length, value.chars().count());
    if value.chars().count() > max_length {
        let truncated: String = value.chars().take(max_length.saturating_sub(3)).collect();
        format!("{truncated}...")
    } else {
        value.to_string()
    }
}

/// Check if a cell has a validation error.
pub fn has_cell_error(
    row_index: u64,
    column_name: &str,
    cell_highlights: &HashMap<(u64, String), (Vec<String>, Option<String>)>,
) -> bool {
    cell_highlights.contains_key(&(row_index, column_name.to_string()))
}

/// Get the color for a cell with validation error.
pub fn get_cell_error_color(
    row_index: u64,
    column_name: &str,
    cell_highlights: &HashMap<(u64, String), (Vec<String>, Option<String>)>,
) -> Option<String> {
    cell_highlights
        .get(&(row_index, column_name.to_string()))
        .and_then(|(_, color)| color.clone())
}

/// Functional core: calculate the visible row range for virtual scrolling.
/// Returns `(start_row, end_row)` where `end_row` is exclusive.
pub fn calculate_visible_range(
    scroll_pos: f64,
    viewport_height: f64,
    row_height: f64,
    buffer_rows: u32,
    total_rows: u64,
) -> (u64, u64) {
    let buffer_rows_u64 = u64::from(buffer_rows);
    let scroll_row = (scroll_pos / row_height) as u64;
    let start_row = scroll_row.saturating_sub(buffer_rows_u64);
    let visible_rows_count = ((viewport_height / row_height) as u64)
        .saturating_add(buffer_rows_u64.saturating_mul(VISIBLE_RANGE_BUFFER_SIDE_COUNT))
        .saturating_add(1);
    let end_row = start_row.saturating_add(visible_rows_count).min(total_rows);
    (start_row, end_row)
}

/// Functional core: format group-by values for display.
/// Returns "All Rows" for empty maps, otherwise "key: value, ..." pairs.
pub fn format_group_values(values: &HashMap<String, String>) -> String {
    if values.is_empty() {
        return "All Rows".to_string();
    }

    let mut entries: Vec<_> = values.iter().collect();
    entries.sort_unstable_by_key(|(left, _)| *left);
    entries
        .into_iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Functional core: compute highlighted rows from an aggregate validation error.
/// Returns a list of `(row_index, color)` pairs to be applied by the shell.
pub fn compute_highlighted_rows(
    affected_original_rows: &[u64],
    color: &Option<String>,
) -> Vec<(u64, Option<String>)> {
    affected_original_rows
        .iter()
        .map(|row_index| (*row_index, color.clone()))
        .collect()
}

/// Functional core: parse a comma-separated string of null value patterns.
/// Always includes empty string as a null value.
pub fn parse_null_values(input: &str) -> Vec<String> {
    let mut null_values: Vec<String> = input.split(',').map(|s| s.trim().to_string()).collect();

    if !null_values.contains(&String::new()) {
        null_values.insert(0, String::new());
    }

    null_values
}

/// Functional core: filter transformations by category.
/// Returns all transformations if category is None.
pub fn filter_transformations_by_category(
    transformations: &[seaglass_registry_model::TransformationMetadata],
    category: Option<&seaglass_registry_model::TransformationCategory>,
) -> Vec<seaglass_registry_model::TransformationMetadata> {
    match category {
        Some(cat) => transformations
            .iter()
            .filter(|m| &m.category == cat)
            .cloned()
            .collect(),
        None => transformations.to_vec(),
    }
}

// =============================================================================
// Virtual table pure functions (moved from seaglass-web)
// =============================================================================

/// Convert hex color to rgba
pub fn hex_to_rgba(hex: &str, opacity: f32) -> String {
    let hex = hex.trim_start_matches('#');

    if hex.len() == 6 && hex.is_ascii() {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&hex[0..2], 16),
            u8::from_str_radix(&hex[2..4], 16),
            u8::from_str_radix(&hex[4..6], 16),
        ) {
            return format!("rgba({r}, {g}, {b}, {opacity})");
        }
    }

    format!("rgba(255, 87, 51, {opacity})")
}

/// Navigation keys recognized by the virtual table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableNavKey {
    ArrowDown,
    ArrowUp,
    PageDown,
    PageUp,
    CtrlHome,
    CtrlEnd,
}

/// Result of a keyboard navigation computation.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyNavResult {
    pub new_row: u64,
    pub new_scroll: f64,
}

/// Input for keyboard navigation computation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyNavInput<'a> {
    pub key: &'a TableNavKey,
    pub current_row: Option<u64>,
    pub scroll_position: f64,
    pub viewport_height: f64,
    pub row_height: f64,
    pub total_rows: u64,
    pub total_height: f64,
}

/// Compute the next row and scroll position for keyboard navigation.
/// Returns `None` when no row is currently selected.
pub fn compute_key_nav(input: KeyNavInput<'_>) -> Option<KeyNavResult> {
    let row = input.current_row?;
    if input.total_rows == 0 {
        return None;
    }
    let max_scroll = (input.total_height - input.viewport_height).max(0.0);

    match input.key {
        TableNavKey::ArrowDown => {
            let new_row = row
                .saturating_add(1)
                .min(input.total_rows.saturating_sub(1));
            let row_bottom = new_row.saturating_add(1) as f64 * input.row_height;
            let viewport_bottom = input.scroll_position + input.viewport_height;
            let new_scroll = if row_bottom > viewport_bottom {
                (row_bottom - input.viewport_height).min(max_scroll)
            } else {
                input.scroll_position
            };
            Some(KeyNavResult {
                new_row,
                new_scroll,
            })
        }
        TableNavKey::ArrowUp => {
            let new_row = row.saturating_sub(1);
            let row_top = new_row as f64 * input.row_height;
            let new_scroll = if row_top < input.scroll_position {
                row_top
            } else {
                input.scroll_position
            };
            Some(KeyNavResult {
                new_row,
                new_scroll,
            })
        }
        TableNavKey::PageDown => {
            let rows_per_page = (input.viewport_height / input.row_height) as u64;
            let new_row = row
                .saturating_add(rows_per_page)
                .min(input.total_rows.saturating_sub(1));
            let new_scroll = (input.scroll_position + input.viewport_height).min(max_scroll);
            Some(KeyNavResult {
                new_row,
                new_scroll,
            })
        }
        TableNavKey::PageUp => {
            let rows_per_page = (input.viewport_height / input.row_height) as u64;
            let new_row = row.saturating_sub(rows_per_page);
            let new_scroll = (input.scroll_position - input.viewport_height).max(0.0);
            Some(KeyNavResult {
                new_row,
                new_scroll,
            })
        }
        TableNavKey::CtrlHome => Some(KeyNavResult {
            new_row: 0,
            new_scroll: 0.0,
        }),
        TableNavKey::CtrlEnd => Some(KeyNavResult {
            new_row: input.total_rows.saturating_sub(1),
            new_scroll: max_scroll,
        }),
    }
}

/// Build a map of (row, column_name) -> color for visible validation errors.
pub fn build_visible_validation_map(
    report: Option<&ValidationReport>,
    start_row: u64,
    end_row: u64,
) -> HashMap<(u64, String), Option<String>> {
    let Some(report) = report else {
        return HashMap::new();
    };
    let mut map = HashMap::with_capacity(report.errors.len());

    for error in &report.errors {
        if let ValidationErrorRecord::RowLevel {
            row, column, color, ..
        } = error
        {
            if let Some(r) = row {
                let row = usize_to_u64(*r, "visible row index");
                if row >= start_row && row < end_row {
                    let key = (row, column.clone());
                    map.insert(key, color.clone());
                }
            }
        }
    }
    map
}

/// Filter highlighted rows to those in the visible range [start, end).
/// Returns a HashMap for O(1) per-row lookup instead of O(N) linear scan.
pub fn filter_visible_highlighted_rows(
    highlighted_rows: &[(u64, Option<String>)],
    start_row: u64,
    end_row: u64,
) -> std::collections::HashMap<u64, Option<String>> {
    highlighted_rows
        .iter()
        .filter(|(row, _)| *row >= start_row && *row < end_row)
        .map(|(row, color)| (*row, color.clone()))
        .collect()
}

/// Compute the CSS class for a table row.
pub fn compute_row_class(row_index: u64, is_selected: bool, is_highlighted: bool) -> &'static str {
    if is_selected {
        "selected"
    } else if is_highlighted {
        "aggregate-affected-row"
    } else if row_index.is_multiple_of(2) {
        "even"
    } else {
        ""
    }
}

/// Compute the inline style for a table row.
pub fn compute_row_style(highlight_color: Option<&str>, row_height: f64) -> String {
    match highlight_color {
        Some(color) => format!(
            "background-color: {}; height: {}px;",
            hex_to_rgba(color, 0.15),
            row_height,
        ),
        None => format!("height: {row_height}px;"),
    }
}

/// Compute the CSS class for a table cell.
pub fn compute_cell_class(
    row_index: u64,
    col_name: Option<&str>,
    is_col_selected: bool,
    validation_map: &HashMap<(u64, String), Option<String>>,
) -> String {
    let mut classes = Vec::new();
    if is_col_selected {
        classes.push("selected");
    }
    if let Some(name) = col_name {
        let key = (row_index, name.to_string());
        if validation_map.contains_key(&key) {
            classes.push("validation-error");
        }
    }
    classes.join(" ")
}

/// Compute the number of selected cells for display purposes.
/// Pure function: no I/O, no side effects.
pub fn compute_selection_count(
    has_selection: bool,
    has_multiple: bool,
    selection: &[(u64, u64)],
) -> u32 {
    if has_multiple {
        selection.len() as u32
    } else if has_selection {
        1
    } else {
        0
    }
}

/// Compute the inline style for a table cell.
pub fn compute_cell_style(
    row_index: u64,
    col_name: Option<&str>,
    validation_map: &HashMap<(u64, String), Option<String>>,
) -> String {
    let Some(name) = col_name else {
        return String::new();
    };
    let key = (row_index, name.to_string());
    match validation_map.get(&key) {
        Some(Some(color)) => format!(
            "background-color: {}; color: var(--color-text-primary);",
            hex_to_rgba(color, 0.2)
        ),
        _ => String::new(),
    }
}

/// Classify a validation color string into a CSS severity class.
///
/// Warning indicators use amber/orange tones; everything else is an error.
pub fn classify_validation_severity(color: Option<&str>) -> &'static str {
    match color {
        Some(c) if c.contains("warning") => "table__cell--warning",
        Some(c)
            if c.eq_ignore_ascii_case(seaglass_constants::colors::VALIDATION_WARNING_HEX_AMBER)
                || c.eq_ignore_ascii_case(
                    seaglass_constants::colors::VALIDATION_WARNING_HEX_ORANGE,
                ) =>
        {
            "table__cell--warning"
        }
        _ => "table__cell--error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compute_key_nav(
        key: &TableNavKey,
        current_row: Option<u64>,
        scroll_position: f64,
        viewport_height: f64,
        row_height: f64,
        total_rows: u64,
        total_height: f64,
    ) -> Option<KeyNavResult> {
        super::compute_key_nav(KeyNavInput {
            key,
            current_row,
            scroll_position,
            viewport_height,
            row_height,
            total_rows,
            total_height,
        })
    }

    #[test]
    fn merge_row_highlights_empty() {
        let aggregate = HashMap::new();
        let dynamic = HashMap::new();
        let merged = merge_row_highlights(&aggregate, &dynamic);
        assert!(merged.is_empty());
    }

    #[test]
    fn merge_row_highlights_dynamic_adds_new() {
        let aggregate = HashMap::new();
        let mut dynamic = HashMap::new();
        dynamic.insert(5, Some("red".to_string()));
        let merged = merge_row_highlights(&aggregate, &dynamic);
        assert!(merged.contains_key(&5));
        assert_eq!(merged[&5].1, Some("red".to_string()));
    }

    #[test]
    fn merge_row_highlights_preserves_existing_messages() {
        let mut aggregate = HashMap::new();
        aggregate.insert(3, (vec!["error msg".to_string()], None));
        let mut dynamic = HashMap::new();
        dynamic.insert(3, Some("blue".to_string()));
        let merged = merge_row_highlights(&aggregate, &dynamic);
        assert_eq!(merged[&3].0, vec!["error msg".to_string()]);
        assert_eq!(merged[&3].1, Some("blue".to_string()));
    }

    #[test]
    fn merge_row_highlights_no_overwrite_existing_color() {
        let mut aggregate = HashMap::new();
        aggregate.insert(3, (vec![], Some("green".to_string())));
        let mut dynamic = HashMap::new();
        dynamic.insert(3, Some("blue".to_string()));
        let merged = merge_row_highlights(&aggregate, &dynamic);
        // Existing color preserved
        assert_eq!(merged[&3].1, Some("green".to_string()));
    }

    #[test]
    fn get_affected_rows_from_highlights() {
        let mut highlights = HashMap::new();
        highlights.insert(1, (vec![], None));
        highlights.insert(5, (vec![], None));
        highlights.insert(10, (vec![], None));
        let rows = get_affected_rows(&highlights);
        assert_eq!(rows.len(), 3);
        assert!(rows.contains(&1));
        assert!(rows.contains(&5));
        assert!(rows.contains(&10));
    }

    #[test]
    fn public_row_key_preserves_valid_index() {
        const ROW_INDEX: usize = 5;
        const EXPECTED_ROW_KEY: u64 = 5;

        assert_eq!(public_row_key(ROW_INDEX), EXPECTED_ROW_KEY);
    }

    #[test]
    fn public_row_key_handles_boundary_index() {
        const BOUNDARY_INDEX: usize = usize::MAX;
        const EXPECTED_ROW_KEY: u64 = u64::MAX;

        assert_eq!(public_row_key(BOUNDARY_INDEX), EXPECTED_ROW_KEY);
    }

    #[test]
    fn truncate_short_value() {
        assert_eq!(truncate_cell_value("hi", 10), "hi");
    }

    #[test]
    fn truncate_long_value() {
        let result = truncate_cell_value("a]".repeat(20).as_str(), 10);
        assert!(result.ends_with("..."));
        assert!(result.len() <= 13); // max_length - 3 + 3
    }

    #[test]
    fn has_cell_error_true() {
        let mut highlights = HashMap::new();
        highlights.insert((0, "name".to_string()), (vec![], None));
        assert!(has_cell_error(0, "name", &highlights));
    }

    #[test]
    fn has_cell_error_false() {
        let highlights = HashMap::new();
        assert!(!has_cell_error(0, "name", &highlights));
    }

    #[test]
    fn cell_error_color() {
        let mut highlights = HashMap::new();
        highlights.insert(
            (0, "name".to_string()),
            (vec![], Some("#ff0000".to_string())),
        );
        assert_eq!(
            get_cell_error_color(0, "name", &highlights),
            Some("#ff0000".to_string())
        );
    }

    #[test]
    fn visible_range_basic() {
        let (start, end) = calculate_visible_range(0.0, 500.0, 40.0, 5, 100);
        assert_eq!(start, 0);
        assert!(end > 0);
        assert!(end <= 100);
    }

    #[test]
    fn visible_range_scrolled() {
        let (start, end) = calculate_visible_range(400.0, 500.0, 40.0, 5, 100);
        assert!(start > 0);
        assert!(end <= 100);
    }

    #[test]
    fn visible_range_end_capped() {
        let (_, end) = calculate_visible_range(0.0, 5000.0, 40.0, 5, 10);
        assert_eq!(end, 10);
    }

    #[test]
    fn format_group_values_empty() {
        let values = HashMap::new();
        assert_eq!(format_group_values(&values), "All Rows");
    }

    #[test]
    fn format_group_values_single() {
        let mut values = HashMap::new();
        values.insert("dept".to_string(), "Sales".to_string());
        let result = format_group_values(&values);
        assert!(result.contains("dept: Sales"));
    }

    #[test]
    fn compute_highlighted_rows_basic() {
        let rows = compute_highlighted_rows(&[0, 5, 10], &Some("#ff0000".to_string()));
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], (0, Some("#ff0000".to_string())));
    }

    #[test]
    fn parse_null_values_basic() {
        let result = parse_null_values("NULL,NA,N/A");
        assert!(result.contains(&"".to_string())); // Always includes empty
        assert!(result.contains(&"NULL".to_string()));
        assert!(result.contains(&"NA".to_string()));
    }

    #[test]
    fn parse_null_values_empty_input() {
        let result = parse_null_values("");
        assert!(result.contains(&"".to_string()));
    }

    #[test]
    fn hex_to_rgba_valid() {
        assert_eq!(hex_to_rgba("#ff0000", 0.5), "rgba(255, 0, 0, 0.5)");
    }

    #[test]
    fn hex_to_rgba_no_hash() {
        assert_eq!(hex_to_rgba("00ff00", 1.0), "rgba(0, 255, 0, 1)");
    }

    #[test]
    fn hex_to_rgba_invalid_fallback() {
        let result = hex_to_rgba("xyz", 0.5);
        assert!(result.starts_with("rgba(255, 87, 51"));
    }

    #[test]
    fn key_nav_arrow_down() {
        let result = compute_key_nav(
            &TableNavKey::ArrowDown,
            Some(0),
            0.0,
            500.0,
            40.0,
            100,
            4000.0,
        );
        assert_eq!(result.unwrap().new_row, 1);
    }

    #[test]
    fn key_nav_arrow_up_at_zero() {
        let result = compute_key_nav(
            &TableNavKey::ArrowUp,
            Some(0),
            0.0,
            500.0,
            40.0,
            100,
            4000.0,
        );
        assert_eq!(result.unwrap().new_row, 0);
    }

    #[test]
    fn key_nav_ctrl_home() {
        let result = compute_key_nav(
            &TableNavKey::CtrlHome,
            Some(50),
            2000.0,
            500.0,
            40.0,
            100,
            4000.0,
        );
        let r = result.unwrap();
        assert_eq!(r.new_row, 0);
        assert_eq!(r.new_scroll, 0.0);
    }

    #[test]
    fn key_nav_ctrl_end() {
        let result = compute_key_nav(
            &TableNavKey::CtrlEnd,
            Some(0),
            0.0,
            500.0,
            40.0,
            100,
            4000.0,
        );
        let r = result.unwrap();
        assert_eq!(r.new_row, 99);
        assert_eq!(r.new_scroll, 3500.0);
    }

    #[test]
    fn key_nav_no_selection() {
        let result = compute_key_nav(&TableNavKey::ArrowDown, None, 0.0, 500.0, 40.0, 100, 4000.0);
        assert!(result.is_none());
    }

    #[test]
    fn key_nav_empty_table() {
        let result = compute_key_nav(&TableNavKey::ArrowDown, Some(0), 0.0, 500.0, 40.0, 0, 0.0);
        assert!(result.is_none());
    }

    #[test]
    fn filter_visible_highlighted_rows_range() {
        let rows = vec![(0, None), (5, None), (10, None), (15, None)];
        let visible = filter_visible_highlighted_rows(&rows, 5, 15);
        assert_eq!(visible.len(), 2); // 5 and 10
        assert!(visible.contains_key(&5));
        assert!(visible.contains_key(&10));
        assert!(!visible.contains_key(&0));
        assert!(!visible.contains_key(&15));
    }

    #[test]
    fn compute_row_class_selected() {
        assert_eq!(compute_row_class(0, true, false), "selected");
    }

    #[test]
    fn compute_row_class_highlighted() {
        assert_eq!(compute_row_class(0, false, true), "aggregate-affected-row");
    }

    #[test]
    fn compute_row_class_even() {
        assert_eq!(compute_row_class(4, false, false), "even");
    }

    #[test]
    fn compute_row_class_odd() {
        assert_eq!(compute_row_class(3, false, false), "");
    }

    #[test]
    fn compute_row_style_with_color() {
        let style = compute_row_style(Some("#ff0000"), 40.0);
        assert!(style.contains("background-color:"));
        assert!(style.contains("40px"));
    }

    #[test]
    fn compute_row_style_no_color() {
        let style = compute_row_style(None, 40.0);
        assert!(!style.contains("background-color:"));
        assert!(style.contains("40px"));
    }

    #[test]
    fn compute_cell_class_with_error() {
        let mut map = HashMap::new();
        map.insert((0, "name".to_string()), None);
        let cls = compute_cell_class(0, Some("name"), false, &map);
        assert!(cls.contains("validation-error"));
    }

    #[test]
    fn compute_selection_count_none() {
        assert_eq!(compute_selection_count(false, false, &[]), 0);
    }

    #[test]
    fn compute_selection_count_single() {
        assert_eq!(compute_selection_count(true, false, &[(0, 0)]), 1);
    }

    #[test]
    fn compute_selection_count_multiple() {
        assert_eq!(
            compute_selection_count(true, true, &[(0, 0), (1, 1), (2, 2)]),
            3
        );
    }

    #[test]
    fn compute_cell_style_no_error() {
        let map = HashMap::new();
        assert_eq!(compute_cell_style(0, Some("col"), &map), "");
    }

    #[test]
    fn compute_cell_style_with_color() {
        let mut map = HashMap::new();
        map.insert((0, "col".to_string()), Some("#ff0000".to_string()));
        let style = compute_cell_style(0, Some("col"), &map);
        assert!(style.contains("background-color:"));
    }
}
