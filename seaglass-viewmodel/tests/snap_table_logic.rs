#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use insta::assert_debug_snapshot;
use std::collections::HashMap;

use seaglass_viewmodel::display::table_logic::{compute_key_nav as compute_key_nav_raw, *};

struct KeyNavCase<'a> {
    key: &'a TableNavKey,
    current_row: Option<u64>,
    scroll_position: f64,
    viewport_height: f64,
    row_height: f64,
    total_rows: u64,
    total_height: f64,
}

fn compute_key_nav_case(input: KeyNavCase<'_>) -> Option<KeyNavResult> {
    compute_key_nav_raw(KeyNavInput {
        key: input.key,
        current_row: input.current_row,
        scroll_position: input.scroll_position,
        viewport_height: input.viewport_height,
        row_height: input.row_height,
        total_rows: input.total_rows,
        total_height: input.total_height,
    })
}

// ---------- merge_row_highlights ----------

#[test]
fn merge_highlights_empty_base_empty_dynamic() {
    let base: HashMap<u64, (Vec<String>, Option<String>)> = HashMap::new();
    let dynamic: HashMap<u64, Option<String>> = HashMap::new();
    let result = merge_row_highlights(&base, &dynamic);
    assert_debug_snapshot!(result);
}

#[test]
fn merge_highlights_dynamic_adds_new_rows() {
    let base: HashMap<u64, (Vec<String>, Option<String>)> = HashMap::new();
    let mut dynamic = HashMap::new();
    dynamic.insert(3, Some("#ff0000".to_string()));
    dynamic.insert(7, None);
    let result = merge_row_highlights(&base, &dynamic);
    // Sort by key for deterministic snapshot
    let mut sorted: Vec<_> = result.into_iter().collect();
    sorted.sort_by_key(|(k, _)| *k);
    assert_debug_snapshot!(sorted);
}

#[test]
fn merge_highlights_overlapping_preserves_messages() {
    let mut base = HashMap::new();
    base.insert(
        2,
        (
            vec![
                "Value out of range".to_string(),
                "Duplicate detected".to_string(),
            ],
            None,
        ),
    );
    base.insert(
        5,
        (
            vec!["Missing value".to_string()],
            Some("#00ff00".to_string()),
        ),
    );

    let mut dynamic = HashMap::new();
    dynamic.insert(2, Some("#ff0000".to_string())); // Should add color but keep messages
    dynamic.insert(5, Some("#0000ff".to_string())); // Existing color preserved
    dynamic.insert(9, Some("#cccccc".to_string())); // New entry

    debug_assert!(
        !base.is_empty(),
        "base map should cover existing highlights"
    );
    debug_assert!(!dynamic.is_empty(), "dynamic map should cover row updates");

    let result = merge_row_highlights(&base, &dynamic);
    let mut sorted: Vec<_> = result.into_iter().collect();
    sorted.sort_by_key(|(k, _)| *k);
    assert_debug_snapshot!(sorted);
}

// ---------- compute_key_nav ----------

#[test]
fn key_nav_full_suite() {
    let keys = [
        (
            "arrow_down_from_middle",
            TableNavKey::ArrowDown,
            Some(50_u64),
        ),
        ("arrow_up_from_middle", TableNavKey::ArrowUp, Some(50_u64)),
        ("page_down_from_top", TableNavKey::PageDown, Some(0_u64)),
        ("page_up_from_bottom", TableNavKey::PageUp, Some(90_u64)),
        ("ctrl_home_from_middle", TableNavKey::CtrlHome, Some(50_u64)),
        ("ctrl_end_from_middle", TableNavKey::CtrlEnd, Some(50_u64)),
        (
            "arrow_down_at_last_row",
            TableNavKey::ArrowDown,
            Some(99_u64),
        ),
        ("arrow_up_at_first_row", TableNavKey::ArrowUp, Some(0_u64)),
        ("no_selection", TableNavKey::ArrowDown, None),
    ];

    debug_assert!(!keys.is_empty(), "keyboard navigation cases should exist");
    debug_assert!(
        keys.iter().any(|(name, _, _)| *name == "no_selection"),
        "keyboard navigation cases should cover empty selection"
    );

    for (name, key, current_row) in &keys {
        let result = compute_key_nav_case(KeyNavCase {
            key,
            current_row: *current_row,
            scroll_position: 2000.0,
            viewport_height: 500.0,
            row_height: 40.0,
            total_rows: 100,
            total_height: 4000.0,
        });
        assert_debug_snapshot!(format!("key_nav_{name}"), result);
    }
}

// ---------- build_visible_validation_map ----------

#[test]
fn visible_validation_map_empty_report() {
    let result = build_visible_validation_map(None, 0, 50);
    assert_debug_snapshot!(result);
}

// ---------- compute_row_style / compute_cell_style ----------

#[test]
fn row_styles_suite() {
    let cases = [
        ("with_color", Some("#ff5733"), 40.0),
        ("no_color", None, 40.0),
        ("tall_row", Some("#00aaff"), 80.0),
    ];

    for (name, color, height) in &cases {
        let style = compute_row_style(*color, *height);
        assert_debug_snapshot!(format!("row_style_{name}"), style);
    }
}

#[test]
fn cell_styles_suite() {
    let mut map = HashMap::new();
    map.insert((0, "email".to_string()), Some("#ff0000".to_string()));
    map.insert((1, "name".to_string()), None);

    let cases = [
        ("with_color", 0, Some("email")),
        ("error_no_color", 1, Some("name")),
        ("no_error", 2, Some("age")),
        ("no_column", 0, None),
    ];

    for (name, row, col) in &cases {
        let style = compute_cell_style(*row, *col, &map);
        assert_debug_snapshot!(format!("cell_style_{name}"), style);
    }
}

// ---------- hex_to_rgba ----------

#[test]
fn hex_to_rgba_conversions() {
    let cases = [
        ("red_half", "#ff0000", 0.5),
        ("green_full", "00ff00", 1.0),
        ("blue_quarter", "#0000ff", 0.25),
        ("invalid_fallback", "xyz", 0.5),
        ("short_invalid", "#fff", 0.5),
    ];

    for (name, hex, opacity) in &cases {
        let result = hex_to_rgba(hex, *opacity as f32);
        assert_debug_snapshot!(format!("hex_rgba_{name}"), result);
    }
}

// ---------- parse_null_values ----------

#[test]
fn parse_null_values_suite() {
    let cases = [
        ("standard", "NULL,NA,N/A"),
        ("empty_input", ""),
        ("with_spaces", " NULL , NA , N/A "),
        ("single_value", "nil"),
    ];

    for (name, input) in &cases {
        let result = parse_null_values(input);
        assert_debug_snapshot!(format!("null_values_{name}"), result);
    }
}
