#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
use seaglass_ui_model::keybindings::KeyboardAction;
use seaglass_viewmodel::display::table_ops::*;

fn nav_action_gen() -> impl hegel::Generator<KeyboardAction> {
    sampled_from(vec![
        KeyboardAction::MoveUp,
        KeyboardAction::MoveDown,
        KeyboardAction::MoveLeft,
        KeyboardAction::MoveRight,
        KeyboardAction::MoveToStart,
        KeyboardAction::MoveToEnd,
        KeyboardAction::PageUp,
        KeyboardAction::PageDown,
        KeyboardAction::FocusFirstCell,
        KeyboardAction::FocusLastCell,
    ])
}

// ---------- navigate_table properties ----------

#[hegel::test]
fn navigation_stays_in_bounds(tc: TestCase) {
    let total_rows = tc.draw(integers::<u64>().min_value(1).max_value(1000));
    let total_cols = tc.draw(integers::<u64>().min_value(1).max_value(100));
    let current_row = tc.draw(integers::<u64>().min_value(0).max_value(999));
    let current_col = tc.draw(integers::<u64>().min_value(0).max_value(99));
    tc.assume(current_row < total_rows);
    tc.assume(current_col < total_cols);

    let action = tc.draw(nav_action_gen());

    if let Some((row, col)) = navigate_table(
        action.clone(),
        current_row,
        current_col,
        total_rows,
        total_cols,
    ) {
        assert!(
            row < total_rows,
            "row {} >= total_rows {} for action {:?}",
            row,
            total_rows,
            action
        );
        assert!(
            col < total_cols,
            "col {} >= total_cols {} for action {:?}",
            col,
            total_cols,
            action
        );
    }
}

#[hegel::test]
fn focus_first_cell_always_zero_zero(tc: TestCase) {
    let total_rows = tc.draw(integers::<u64>().min_value(1).max_value(1000));
    let total_cols = tc.draw(integers::<u64>().min_value(1).max_value(100));
    let current_row = tc.draw(integers::<u64>().min_value(0).max_value(999));
    let current_col = tc.draw(integers::<u64>().min_value(0).max_value(99));
    tc.assume(current_row < total_rows);
    tc.assume(current_col < total_cols);

    let result = navigate_table(
        KeyboardAction::FocusFirstCell,
        current_row,
        current_col,
        total_rows,
        total_cols,
    );
    assert_eq!(result, Some((0, 0)));
}

#[hegel::test]
fn focus_last_cell_always_bottom_right(tc: TestCase) {
    let total_rows = tc.draw(integers::<u64>().min_value(1).max_value(1000));
    let total_cols = tc.draw(integers::<u64>().min_value(1).max_value(100));
    let current_row = tc.draw(integers::<u64>().min_value(0).max_value(999));
    let current_col = tc.draw(integers::<u64>().min_value(0).max_value(99));
    tc.assume(current_row < total_rows);
    tc.assume(current_col < total_cols);

    let result = navigate_table(
        KeyboardAction::FocusLastCell,
        current_row,
        current_col,
        total_rows,
        total_cols,
    );
    assert_eq!(
        result,
        Some((total_rows.saturating_sub(1), total_cols.saturating_sub(1)))
    );
}

// ---------- search_table_data properties ----------

#[hegel::test]
fn search_empty_query_returns_empty(tc: TestCase) {
    let rows = tc.draw(integers::<usize>().min_value(0).max_value(10));
    let cols = tc.draw(integers::<usize>().min_value(1).max_value(5));
    let table_data: Vec<Vec<String>> = (0..rows)
        .map(|_| {
            (0..cols)
                .map(|_| tc.draw(text().min_size(0).max_size(20)))
                .collect()
        })
        .collect();
    let column_names: Vec<String> = (0..cols).map(|i| format!("col_{i}")).collect();

    let is_case_sensitive = tc.draw(booleans());
    let results = search_table_data(&table_data, &column_names, "", is_case_sensitive);

    assert!(
        results.is_empty(),
        "search with empty query should return []"
    );
}

#[hegel::test]
fn search_results_valid_indices(tc: TestCase) {
    let rows = tc.draw(integers::<usize>().min_value(1).max_value(10));
    let cols = tc.draw(integers::<usize>().min_value(1).max_value(5));
    let table_data: Vec<Vec<String>> = (0..rows)
        .map(|_| {
            (0..cols)
                .map(|_| tc.draw(text().min_size(1).max_size(20)))
                .collect()
        })
        .collect();
    let column_names: Vec<String> = (0..cols).map(|i| format!("col_{i}")).collect();

    let query = tc.draw(text().min_size(1).max_size(5));

    let results = search_table_data(&table_data, &column_names, &query, false);

    for (row, col, _) in &results {
        let row_result = usize::try_from(*row);
        assert!(row_result.is_ok(), "row fits usize");
        let Ok(row) = row_result else {
            return;
        };
        let col_result = usize::try_from(*col);
        assert!(col_result.is_ok(), "col fits usize");
        let Ok(col) = col_result else {
            return;
        };
        assert!(
            row < table_data.len(),
            "result row {row} >= table_data.len() {}",
            table_data.len()
        );
        assert!(
            col < table_data[row].len(),
            "result col {col} >= row len {}",
            table_data[row].len()
        );
    }
}

#[hegel::test]
fn case_insensitive_finds_at_least_as_many(tc: TestCase) {
    let rows = tc.draw(integers::<usize>().min_value(1).max_value(10));
    let cols = tc.draw(integers::<usize>().min_value(1).max_value(5));
    let table_data: Vec<Vec<String>> = (0..rows)
        .map(|_| {
            (0..cols)
                .map(|_| tc.draw(text().min_size(1).max_size(20)))
                .collect()
        })
        .collect();
    let column_names: Vec<String> = (0..cols).map(|i| format!("col_{i}")).collect();

    let query = tc.draw(text().min_size(1).max_size(5));

    let sensitive = search_table_data(&table_data, &column_names, &query, true);
    let insensitive = search_table_data(&table_data, &column_names, &query, false);

    assert!(
        insensitive.len() >= sensitive.len(),
        "case-insensitive ({}) found fewer than case-sensitive ({})",
        insensitive.len(),
        sensitive.len()
    );
}

#[hegel::test]
fn search_finds_inserted_value(tc: TestCase) {
    let rows = tc.draw(integers::<usize>().min_value(1).max_value(10));
    let cols = tc.draw(integers::<usize>().min_value(1).max_value(5));
    let mut table_data: Vec<Vec<String>> = (0..rows)
        .map(|_| {
            (0..cols)
                .map(|_| tc.draw(text().min_size(1).max_size(10)))
                .collect()
        })
        .collect();
    let column_names: Vec<String> = (0..cols).map(|i| format!("col_{i}")).collect();

    // Insert a unique needle at a random position
    let needle = "UNIQUE_NEEDLE_12345";
    let target_row = tc.draw(
        integers::<usize>()
            .min_value(0)
            .max_value(rows.saturating_sub(1)),
    );
    let target_col = tc.draw(
        integers::<usize>()
            .min_value(0)
            .max_value(cols.saturating_sub(1)),
    );
    table_data[target_row][target_col] = needle.to_string();

    let results = search_table_data(&table_data, &column_names, needle, true);

    assert!(
        !results.is_empty(),
        "should find inserted needle at ({target_row}, {target_col})"
    );
    let is_needle_found = results.iter().any(|(row, col, _)| {
        matches!(usize::try_from(*row), Ok(found_row) if found_row == target_row)
            && matches!(usize::try_from(*col), Ok(found_col) if found_col == target_col)
    });
    assert!(
        is_needle_found,
        "needle at ({target_row}, {target_col}) not in results: {results:?}"
    );
}
