#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_dataframe_display_adapter::dataframe::display::{
    DataFrameDisplayService, DisplayConfig,
};
use seaglass_dataframe_display_adapter::dataframe::extractor::DataFrameExtractor;
use seaglass_dataframe_display_adapter::dataframe::formatter::DataFrameFormatter;

const DISPLAY_MAX_ROWS: usize = 100;
const DISPLAY_MAX_COLS: usize = 20;
const DISPLAY_MAX_STRING_LENGTH: usize = 50;
const DISPLAY_PRECISION: usize = 3;
const FIRST_PAGE: usize = 0;
const TABLE_PAGE_SIZE: usize = 3;
const ZERO_PAGE_SIZE: usize = 0;
const VIEWPORT_START_ROW: usize = 1;
const VIEWPORT_END_ROW: usize = 3;
const VIEWPORT_START_COL: usize = 0;
const VIEWPORT_END_COL: usize = 2;
const REVERSED_START_COL: usize = 2;
const REVERSED_END_COL: usize = 1;
const WIDE_VALUES: [i128; 2] = [i64::MAX as i128 + u64::MAX as i128, i64::MIN as i128];
const WIDE_RESULT_COLUMN: &str = "wide_result";

fn must_ok<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            std::process::abort();
        }
    }
}

fn must_some<T>(option: Option<T>, context: &str) -> T {
    match option {
        Some(value) => value,
        None => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

fn default_display_config() -> DisplayConfig {
    DisplayConfig {
        max_rows: DISPLAY_MAX_ROWS,
        max_cols: DISPLAY_MAX_COLS,
        truncate_strings: true,
        max_string_length: DISPLAY_MAX_STRING_LENGTH,
        show_index: true,
        precision: DISPLAY_PRECISION,
    }
}

// --- DataFrameFormatter ---

#[test]
fn format_value_null() {
    let fmt = DataFrameFormatter::new();
    assert_eq!(fmt.format_value(&AnyValue::Null), "null");
}

#[test]
fn format_value_boolean() {
    let fmt = DataFrameFormatter::new();
    assert_eq!(fmt.format_value(&AnyValue::Boolean(true)), "true");
    assert_eq!(fmt.format_value(&AnyValue::Boolean(false)), "false");
}

#[test]
fn format_value_string() {
    let fmt = DataFrameFormatter::new();
    assert_eq!(fmt.format_value(&AnyValue::String("hello")), "hello");
    assert_eq!(fmt.format_value(&AnyValue::String("")), "");
}

#[test]
fn format_value_integers() {
    let fmt = DataFrameFormatter::new();
    assert_eq!(fmt.format_value(&AnyValue::Int32(42)), "42");
    assert_eq!(fmt.format_value(&AnyValue::Int64(-100)), "-100");
    assert_eq!(fmt.format_value(&AnyValue::UInt8(255)), "255");
    assert_eq!(fmt.format_value(&AnyValue::UInt32(0)), "0");
}

#[test]
fn int128_values_display_exactly_without_float_narrowing() {
    let result = must_ok(
        DataFrame::new(
            WIDE_VALUES.len(),
            vec![Column::new(WIDE_RESULT_COLUMN.into(), WIDE_VALUES)],
        ),
        "build Int128 display dataframe",
    );
    assert_eq!(
        must_ok(
            result.column(WIDE_RESULT_COLUMN),
            "look up Int128 result column"
        )
        .dtype(),
        &DataType::Int128
    );

    let table =
        DataFrameDisplayService::extract_table_data_cached(&result, FIRST_PAGE, TABLE_PAGE_SIZE);
    assert_eq!(table.column_types, vec!["Integer"]);
    assert_eq!(table.rows[0][0], WIDE_VALUES[0].to_string());
    assert_eq!(table.rows[1][0], WIDE_VALUES[1].to_string());
}

#[test]
fn format_value_float_whole_number() {
    let fmt = DataFrameFormatter::new();
    // Whole floats display without decimals
    assert_eq!(fmt.format_value(&AnyValue::Float64(42.0)), "42");
}

#[test]
fn format_value_float_fractional() {
    let fmt = DataFrameFormatter::new();
    // Default precision is 3
    assert_eq!(fmt.format_value(&AnyValue::Float64(3.14159)), "3.142");
    assert_eq!(fmt.format_value(&AnyValue::Float32(1.5)), "1.500");
}

#[test]
fn format_value_float_special() {
    let fmt = DataFrameFormatter::new();
    assert_eq!(fmt.format_value(&AnyValue::Float64(f64::NAN)), "NaN");
    assert_eq!(fmt.format_value(&AnyValue::Float64(f64::INFINITY)), "Inf");
    assert_eq!(
        fmt.format_value(&AnyValue::Float64(f64::NEG_INFINITY)),
        "-Inf"
    );
}

#[test]
fn format_value_date() {
    let fmt = DataFrameFormatter::new();
    // Day 0 = 1970-01-01, Day 365 = 1971-01-01
    assert_eq!(fmt.format_value(&AnyValue::Date(0)), "1970-01-01");
    assert_eq!(fmt.format_value(&AnyValue::Date(365)), "1971-01-01");
}

#[test]
fn format_value_time() {
    let fmt = DataFrameFormatter::new();
    // 1 hour + 30 min + 45 sec in nanoseconds
    let ns = 3_600_000_000_000_i64 + 30 * 60_000_000_000 + 45 * 1_000_000_000;
    assert_eq!(fmt.format_value(&AnyValue::Time(ns)), "01:30:45");
}

#[test]
fn format_series_truncates() {
    let fmt = DataFrameFormatter::new();
    let s = Series::new("nums".into(), &[1i64, 2, 3, 4, 5]);
    let result = fmt.format_series(&s, 3);
    assert!(result.contains("nums"));
    assert!(result.contains('1'));
    assert!(result.contains('3'));
    assert!(result.contains("..."));
}

#[test]
fn format_series_short() {
    let fmt = DataFrameFormatter::new();
    let s = Series::new("x".into(), &[10i64, 20]);
    let result = fmt.format_series(&s, 10);
    assert!(result.contains("10"));
    assert!(result.contains("20"));
    assert!(!result.contains("..."));
}

// --- DataFrameExtractor ---

fn sample_df() -> DataFrame {
    must_ok(
        df! {
            "name" => &["Alice", "Bob", "Carol", "Dave", "Eve"],
            "age" => &[30i64, 25, 35, 28, 32],
            "score" => &[85.5, 92.0, 78.3, 95.1, 88.0],
        },
        "build dataframe-display sample dataframe",
    )
}

#[test]
fn extractor_get_column_exists() {
    let df = sample_df();
    let ext = DataFrameExtractor::new();
    let column = must_some(ext.get_column(&df, "name"), "expected name column");
    assert_eq!(column.len(), 5);
}

#[test]
fn extractor_get_column_missing() {
    let df = sample_df();
    let ext = DataFrameExtractor::new();
    assert!(ext.get_column(&df, "nonexistent").is_none());
}

#[test]
fn extractor_get_row_valid() {
    let df = sample_df();
    let ext = DataFrameExtractor::new();
    let row = must_some(ext.get_row(&df, 0), "expected row 0 to exist");
    assert_eq!(row.len(), 3);
}

#[test]
fn extractor_get_row_out_of_bounds() {
    let df = sample_df();
    let ext = DataFrameExtractor::new();
    assert!(ext.get_row(&df, 100).is_none());
}

#[test]
fn extractor_get_cell() {
    let df = sample_df();
    let ext = DataFrameExtractor::new();
    let cell = must_some(ext.get_cell(&df, 1, "name"), "expected name cell to exist");
    // AnyValue::String wraps in quotes when Display'd
    let formatted = format!("{cell}");
    assert!(formatted.contains("Bob"), "expected Bob in '{formatted}'");
}

#[test]
fn extractor_get_cell_missing_column() {
    let df = sample_df();
    let ext = DataFrameExtractor::new();
    assert!(ext.get_cell(&df, 0, "nope").is_none());
}

#[test]
fn extractor_column_names() {
    let df = sample_df();
    let ext = DataFrameExtractor::new();
    let names = ext.get_column_names(&df);
    assert_eq!(names, vec!["name", "age", "score"]);
}

#[test]
fn extractor_column_types() {
    let df = sample_df();
    let ext = DataFrameExtractor::new();
    let types = ext.get_column_types(&df);
    assert_eq!(types.len(), 3);
    assert!(types.iter().any(|(n, _)| n == "age"));
}

#[test]
fn extractor_shape() {
    let df = sample_df();
    let ext = DataFrameExtractor::new();
    assert_eq!(ext.get_shape(&df), (5, 3));
}

#[test]
fn extractor_is_empty() {
    let ext = DataFrameExtractor::new();
    let empty = DataFrame::empty();
    assert!(ext.is_empty(&empty));
    assert!(!ext.is_empty(&sample_df()));
}

#[test]
fn extractor_extract_subset_limits_rows() {
    let df = sample_df();
    let ext = DataFrameExtractor::new();
    let sub = ext.extract_subset(&df, 2, None);
    assert_eq!(sub.height(), 2);
    assert_eq!(sub.width(), 3);
}

#[test]
fn extractor_extract_subset_selects_columns() {
    let df = sample_df();
    let ext = DataFrameExtractor::new();
    let sub = ext.extract_subset(
        &df,
        100,
        Some(vec!["name".to_string(), "score".to_string()]),
    );
    assert_eq!(sub.width(), 2);
    assert_eq!(sub.height(), 5);
}

// --- DataFrameDisplayService ---

#[test]
fn display_extract_table_data_page_zero() {
    let df = sample_df();
    let td = DataFrameDisplayService::extract_table_data_cached(&df, FIRST_PAGE, TABLE_PAGE_SIZE);
    assert_eq!(td.rows.len(), TABLE_PAGE_SIZE);
    assert_eq!(td.column_names, vec!["name", "age", "score"]);
    assert_eq!(td.column_types, vec!["Text", "Integer", "Decimal"]);
    assert_eq!(td.total_rows, 5);
}

#[test]
fn display_extract_table_data_preserves_cached_cell_format() {
    let df = sample_df();
    let td = DataFrameDisplayService::extract_table_data_cached(&df, FIRST_PAGE, TABLE_PAGE_SIZE);

    assert_eq!(td.rows[0], vec!["\"Alice\"", "30", "85.5"]);
    assert_eq!(td.rows[1], vec!["\"Bob\"", "25", "92.0"]);
}

#[test]
fn display_extract_table_data_zero_page_size_degrades_to_empty_rows() {
    let df = sample_df();
    let td = DataFrameDisplayService::extract_table_data_cached(&df, FIRST_PAGE, ZERO_PAGE_SIZE);

    assert!(td.rows.is_empty());
    assert_eq!(td.column_names, vec!["name", "age", "score"]);
    assert_eq!(td.total_rows, 5);
}

#[test]
fn display_extract_table_data_page_one() {
    let df = sample_df();
    let td = DataFrameDisplayService::extract_table_data_cached(&df, 1, 3);
    // Page 1 with page_size 3: rows 3..5 → 2 rows
    assert_eq!(td.rows.len(), 2);
}

#[test]
fn display_extract_table_data_past_end() {
    let df = sample_df();
    let td = DataFrameDisplayService::extract_table_data_cached(&df, 10, 3);
    // Page 10 is way past the data
    assert_eq!(td.rows.len(), 0);
}

#[test]
fn display_extract_viewport_data() {
    let df = sample_df();
    let vd = DataFrameDisplayService::extract_viewport_data_cached(
        &df,
        VIEWPORT_START_ROW,
        VIEWPORT_END_ROW,
        VIEWPORT_START_COL,
        VIEWPORT_END_COL,
    );
    assert_eq!(vd.rows.len(), 2); // rows 1..3
    assert_eq!(vd.column_names.len(), 2); // cols 0..2
    assert_eq!(vd.rows[0], vec!["\"Bob\"", "25"]);
    assert_eq!(vd.rows[1], vec!["\"Carol\"", "35"]);
}

#[test]
fn display_extract_viewport_reversed_columns_degrade_to_empty_cells() {
    let df = sample_df();
    let vd = DataFrameDisplayService::extract_viewport_data_cached(
        &df,
        VIEWPORT_START_COL,
        VIEWPORT_END_COL,
        REVERSED_START_COL,
        REVERSED_END_COL,
    );

    assert_eq!(vd.rows.len(), VIEWPORT_END_COL);
    assert!(vd.column_names.is_empty());
    assert!(vd.rows.iter().all(Vec::is_empty));
}

#[test]
fn display_format_dataframe_basic() {
    let df = sample_df();
    let svc = DataFrameDisplayService::new();
    let config = default_display_config();
    let output = svc.format_dataframe(&df, &config);
    assert!(output.contains("name"));
    assert!(output.contains("Alice"));
    assert!(output.contains("Eve"));
}

#[test]
fn display_to_html() {
    let df = sample_df();
    let svc = DataFrameDisplayService::new();
    let html = svc.to_html(&df);
    assert!(html.starts_with("<table"));
    assert!(html.contains("<th>name</th>"));
    assert!(html.contains("<td>Bob</td>"));
    assert!(html.ends_with("</table>"));
}
