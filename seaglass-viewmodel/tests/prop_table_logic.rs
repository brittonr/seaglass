#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
use seaglass_viewmodel::display::table_logic::{compute_key_nav as compute_key_nav_raw, *};

const _: () = assert!(usize::BITS <= u64::BITS);

struct KeyNavCase<'a> {
    key: &'a TableNavKey,
    current_row: Option<u64>,
    scroll_position: f64,
    view: f64,
    row: f64,
    total_rows: u64,
    total: f64,
}

fn usize_to_u64(value: usize) -> u64 {
    value as u64
}

fn compute_key_nav_case(input: KeyNavCase<'_>) -> Option<KeyNavResult> {
    compute_key_nav_raw(KeyNavInput {
        key: input.key,
        current_row: input.current_row,
        scroll_position: input.scroll_position,
        viewport_height: input.view,
        row_height: input.row,
        total_rows: input.total_rows,
        total_height: input.total,
    })
}

// ---------- calculate_visible_range properties ----------

#[hegel::test(test_cases = 200)]
fn visible_range_bounded(tc: TestCase) {
    let total_rows = tc.draw(integers::<usize>().min_value(1).max_value(10_000));
    let row = tc.draw(
        floats::<f64>()
            .min_value(10.0)
            .max_value(100.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let view = tc.draw(
        floats::<f64>()
            .min_value(100.0)
            .max_value(5000.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    // Keep scroll within the data range so start <= end is guaranteed
    let max_scroll = (total_rows as f64 * row).max(1.0);
    let scroll_pos = tc.draw(
        floats::<f64>()
            .min_value(0.0)
            .max_value(max_scroll)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let buffer_rows = tc.draw(integers::<u32>().min_value(0).max_value(50));

    let (start, end) =
        calculate_visible_range(scroll_pos, view, row, buffer_rows, usize_to_u64(total_rows));

    assert!(start <= end, "start {start} > end {end}");
    assert!(
        end <= usize_to_u64(total_rows),
        "end {end} > total_rows {total_rows}"
    );
}

#[hegel::test(test_cases = 200)]
fn visible_range_covers_viewport(tc: TestCase) {
    let total_rows = tc.draw(integers::<usize>().min_value(100).max_value(10_000));
    let row = tc.draw(
        floats::<f64>()
            .min_value(20.0)
            .max_value(60.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let view = tc.draw(
        floats::<f64>()
            .min_value(200.0)
            .max_value(1000.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let max_scroll = (total_rows as f64 * row - view).max(0.0);
    let scroll_pos = tc.draw(
        floats::<f64>()
            .min_value(0.0)
            .max_value(max_scroll.max(1.0))
            .allow_nan(false)
            .allow_infinity(false),
    );

    let (start, end) = calculate_visible_range(scroll_pos, view, row, 0, usize_to_u64(total_rows));
    let covered = (end.saturating_sub(start)) as f64 * row;

    assert!(
        covered >= view,
        "visible range covers {covered}px but viewport is {view}px (rows {start}..{end})"
    );
}

// ---------- compute_key_nav properties ----------

#[hegel::test]
fn key_nav_stays_in_bounds(tc: TestCase) {
    let total_rows = tc.draw(integers::<usize>().min_value(1).max_value(10_000));
    let current_row = tc.draw(integers::<usize>().min_value(0).max_value(9_999));
    tc.assume(current_row < total_rows);

    let row = 40.0;
    let view = 500.0;
    let total = total_rows as f64 * row;
    let max_scroll = (total - view).max(0.0);
    let scroll_pos = tc.draw(
        floats::<f64>()
            .min_value(0.0)
            .max_value(max_scroll.max(1.0))
            .allow_nan(false)
            .allow_infinity(false),
    );

    let nav_keys = vec![
        TableNavKey::ArrowDown,
        TableNavKey::ArrowUp,
        TableNavKey::PageDown,
        TableNavKey::PageUp,
        TableNavKey::CtrlHome,
        TableNavKey::CtrlEnd,
    ];
    let key = tc.draw(sampled_from(nav_keys));

    if let Some(result) = compute_key_nav_case(KeyNavCase {
        key: &key,
        current_row: Some(usize_to_u64(current_row)),
        scroll_position: scroll_pos,
        view,
        row,
        total_rows: usize_to_u64(total_rows),
        total,
    }) {
        assert!(
            result.new_row < usize_to_u64(total_rows),
            "row {} >= total_rows {} for key {:?}",
            result.new_row,
            total_rows,
            key
        );
        assert!(
            result.new_scroll >= 0.0,
            "scroll {} < 0 for key {:?}",
            result.new_scroll,
            key
        );
        assert!(
            result.new_scroll <= max_scroll + 1.0,
            "scroll {} > max_scroll {} for key {:?}",
            result.new_scroll,
            max_scroll,
            key
        );
    }
}

#[hegel::test]
fn key_nav_ctrl_home_always_zero(tc: TestCase) {
    let total_rows = tc.draw(integers::<usize>().min_value(1).max_value(10_000));
    let current_row = tc.draw(integers::<usize>().min_value(0).max_value(9_999));
    tc.assume(current_row < total_rows);

    let total = total_rows as f64 * 40.0;
    let scroll = tc.draw(
        floats::<f64>()
            .min_value(0.0)
            .max_value(total)
            .allow_nan(false)
            .allow_infinity(false),
    );

    let result = compute_key_nav_case(KeyNavCase {
        key: &TableNavKey::CtrlHome,
        current_row: Some(usize_to_u64(current_row)),
        scroll_position: scroll,
        view: 500.0,
        row: 40.0,
        total_rows: usize_to_u64(total_rows),
        total,
    });

    assert!(
        result.is_some(),
        "CtrlHome should always produce navigation state"
    );
    let Some(r) = result else {
        return;
    };
    assert_eq!(r.new_row, 0, "CtrlHome should go to row 0");
    assert_eq!(r.new_scroll, 0.0, "CtrlHome should scroll to 0");
}

#[hegel::test]
fn key_nav_ctrl_end_always_last(tc: TestCase) {
    let total_rows = tc.draw(integers::<usize>().min_value(1).max_value(10_000));
    let current_row = tc.draw(integers::<usize>().min_value(0).max_value(9_999));
    tc.assume(current_row < total_rows);

    let row = 40.0;
    let view = 500.0;
    let total = total_rows as f64 * row;

    let result = compute_key_nav_case(KeyNavCase {
        key: &TableNavKey::CtrlEnd,
        current_row: Some(usize_to_u64(current_row)),
        scroll_position: 0.0,
        view,
        row,
        total_rows: usize_to_u64(total_rows),
        total,
    });

    assert!(
        result.is_some(),
        "CtrlEnd should always produce navigation state"
    );
    let Some(r) = result else {
        return;
    };
    assert_eq!(
        r.new_row,
        usize_to_u64(total_rows.saturating_sub(1)),
        "CtrlEnd should go to last row"
    );
    let max_scroll = (total - view).max(0.0);
    assert!(
        (r.new_scroll - max_scroll).abs() < 1e-6,
        "CtrlEnd scroll {} != max_scroll {}",
        r.new_scroll,
        max_scroll
    );
}

#[hegel::test]
fn arrow_down_monotonically_increasing(tc: TestCase) {
    let total_rows = tc.draw(integers::<usize>().min_value(2).max_value(10_000));
    let current_row = tc.draw(integers::<usize>().min_value(0).max_value(9_998));
    tc.assume(current_row < total_rows);

    let total = total_rows as f64 * 40.0;

    let result = compute_key_nav_case(KeyNavCase {
        key: &TableNavKey::ArrowDown,
        current_row: Some(usize_to_u64(current_row)),
        scroll_position: 0.0,
        view: 500.0,
        row: 40.0,
        total_rows: usize_to_u64(total_rows),
        total,
    });

    assert!(
        result.is_some(),
        "ArrowDown should always produce navigation state"
    );
    let Some(r) = result else {
        return;
    };
    assert!(
        r.new_row >= usize_to_u64(current_row),
        "ArrowDown went backwards: {} -> {}",
        current_row,
        r.new_row
    );
}

#[hegel::test]
fn arrow_up_monotonically_decreasing(tc: TestCase) {
    let total_rows = tc.draw(integers::<usize>().min_value(2).max_value(10_000));
    let current_row = tc.draw(integers::<usize>().min_value(0).max_value(9_998));
    tc.assume(current_row < total_rows);

    let total = total_rows as f64 * 40.0;

    let result = compute_key_nav_case(KeyNavCase {
        key: &TableNavKey::ArrowUp,
        current_row: Some(usize_to_u64(current_row)),
        scroll_position: current_row as f64 * 40.0,
        view: 500.0,
        row: 40.0,
        total_rows: usize_to_u64(total_rows),
        total,
    });

    assert!(
        result.is_some(),
        "ArrowUp should always produce navigation state"
    );
    let Some(r) = result else {
        return;
    };
    assert!(
        r.new_row <= usize_to_u64(current_row),
        "ArrowUp went forwards: {} -> {}",
        current_row,
        r.new_row
    );
}

#[hegel::test]
fn key_nav_none_selection_returns_none(tc: TestCase) {
    let total_rows = tc.draw(integers::<usize>().min_value(1).max_value(1000));
    let nav_keys = vec![
        TableNavKey::ArrowDown,
        TableNavKey::ArrowUp,
        TableNavKey::PageDown,
        TableNavKey::PageUp,
        TableNavKey::CtrlHome,
        TableNavKey::CtrlEnd,
    ];
    let key = tc.draw(sampled_from(nav_keys));
    let total = total_rows as f64 * 40.0;

    let result = compute_key_nav_case(KeyNavCase {
        key: &key,
        current_row: None,
        scroll_position: 0.0,
        view: 500.0,
        row: 40.0,
        total_rows: usize_to_u64(total_rows),
        total,
    });
    assert!(result.is_none(), "should return None when no row selected");
}

// ---------- truncate_cell_value properties ----------

#[hegel::test]
fn truncate_preserves_short_strings(tc: TestCase) {
    let max_len = tc.draw(integers::<usize>().min_value(5).max_value(200));
    let value = tc.draw(text().min_size(0).max_size(max_len));
    tc.assume(value.len() <= max_len);

    let result = truncate_cell_value(&value, usize_to_u64(max_len));
    assert_eq!(
        result, value,
        "short string should be unchanged: input={value:?}, output={result:?}"
    );
}

#[hegel::test]
fn truncate_output_length_bounded(tc: TestCase) {
    let max_len = tc.draw(integers::<usize>().min_value(4).max_value(200));
    let value = tc.draw(text().min_size(0).max_size(500));

    let result = truncate_cell_value(&value, usize_to_u64(max_len));
    let result_chars = result.chars().count();
    let input_chars = value.chars().count();

    if input_chars > max_len {
        // Truncated: (max_len - 3) chars + "..." (3 chars) = max_len chars
        assert!(
            result_chars <= max_len,
            "truncated char count {} > max_length {} for input char count {}",
            result_chars,
            max_len,
            input_chars
        );
        assert!(
            result.ends_with("..."),
            "truncated output should end with '...'"
        );
    } else {
        assert_eq!(result, value, "short strings should be unchanged");
    }
}

// ---------- parse_null_values properties ----------

#[hegel::test]
fn parse_null_values_always_includes_empty(tc: TestCase) {
    let input = tc.draw(text().min_size(0).max_size(100));
    let result = parse_null_values(&input);
    assert!(
        result.contains(&String::new()),
        "should always include empty string, got: {result:?}"
    );
}

// ---------- filter_visible_highlighted_rows properties ----------

#[hegel::test]
fn filter_visible_rows_subset(tc: TestCase) {
    let count = tc.draw(integers::<usize>().min_value(0).max_value(100));
    let rows: Vec<(u64, Option<String>)> = (0..count)
        .map(|_| {
            let idx = tc.draw(integers::<usize>().min_value(0).max_value(999));
            (usize_to_u64(idx), None)
        })
        .collect();

    let start = tc.draw(integers::<usize>().min_value(0).max_value(500));
    let end = tc.draw(integers::<usize>().min_value(0).max_value(1000));
    tc.assume(start <= end);
    let start = usize_to_u64(start);
    let end = usize_to_u64(end);

    let visible = filter_visible_highlighted_rows(&rows, start, end);

    for row_idx in visible.keys() {
        assert!(*row_idx >= start, "row {row_idx} below start {start}");
        assert!(*row_idx < end, "row {row_idx} not in [{start}, {end})");
    }
}

// ---------- hex_to_rgba properties ----------

#[hegel::test]
fn hex_to_rgba_always_returns_rgba(tc: TestCase) {
    let hex = tc.draw(text().min_size(0).max_size(20));
    let opacity = tc.draw(
        floats::<f32>()
            .min_value(0.0)
            .max_value(1.0)
            .allow_nan(false)
            .allow_infinity(false),
    );

    let result = hex_to_rgba(&hex, opacity);
    assert!(
        result.starts_with("rgba("),
        "should always return rgba(...), got: {result}"
    );
}
