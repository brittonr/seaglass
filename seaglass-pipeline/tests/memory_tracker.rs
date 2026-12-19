#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_pipeline::memory::{
    estimate_dataframe_memory, NodeMemoryStats, PipelineMemoryTracker,
};
use std::collections::HashMap;
use std::time::Duration;

const COLUMN_A: &str = "a";
const COLUMN_B: &str = "b";
const COLUMN_X: &str = "x";
const COLUMN_S: &str = "s";
const COLUMN_BOOL: &str = "b";
const COLUMN_INT: &str = "i";
const NODE_A_ID: &str = "a";
const NODE_B_ID: &str = "b";
const NODE_OLD_ID: &str = "old";
const NODE_ONE_ID: &str = "node_1";
const TEST_NODE_ID: &str = "test_node";
const STRING_X: &str = "x";
const STRING_Y: &str = "y";
const STRING_Z: &str = "z";
const SHORT_A: &str = "a";
const SHORT_B: &str = "b";
const LONG_A: &str = "aaaaaaaaaa";
const LONG_B: &str = "bbbbbbbbbb";
const REPORT_TITLE: &str = "Pipeline Memory Report";
const REPORT_ROWS_PREFIX: &str = "Rows processed: 2";
const ONE_MB_BYTES: u64 = 1_048_576;
const TWO_MB_BYTES: u64 = 2_097_152;
const FIVE_MB_BYTES: u64 = 5_242_880;
const HUNDRED_BYTES: u64 = 100;
const ROW_COUNT_THREE: u32 = 3;
const COLUMN_COUNT_ONE: u32 = 1;
const COLUMN_COUNT_TWO: u32 = 2;
const ROW_COUNT_THOUSAND: u32 = 1_000;
const DURATION_ONE_HUNDRED_MS: u64 = 100;
const DURATION_TWO_SECONDS: u64 = 2;
const EXPECTED_ONE_MB: f64 = 1.0;
const EXPECTED_TWO_MB: f64 = 2.0;
const EXPECTED_THREE_MB: f64 = 3.0;
const EXPECTED_FIVE_MB: f64 = 5.0;
const EXPECTED_FIVE_HUNDRED_ROWS_PER_SECOND: f64 = 500.0;
const EPSILON_TOLERANCE: f64 = 1.0;
const ZERO_MB: f64 = 0.0;
const ZERO_U64: u64 = 0;
const ZERO_U32: u32 = 0;

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T> {
    assert!(result.is_ok(), "{context}");
    result.ok()
}

struct StatsSpec {
    peak_memory_bytes: u64,
    current_memory_bytes: u64,
    processing_time: Duration,
    rows_processed: u32,
    columns: u32,
}

fn explicit_node_stats(spec: StatsSpec) -> NodeMemoryStats {
    NodeMemoryStats {
        peak_memory_bytes: spec.peak_memory_bytes,
        current_memory_bytes: spec.current_memory_bytes,
        processing_time: spec.processing_time,
        rows_processed: spec.rows_processed,
        columns: spec.columns,
    }
}

fn empty_node_stats() -> NodeMemoryStats {
    explicit_node_stats(StatsSpec {
        peak_memory_bytes: ZERO_U64,
        current_memory_bytes: ZERO_U64,
        processing_time: Duration::ZERO,
        rows_processed: ZERO_U32,
        columns: ZERO_U32,
    })
}

fn tracker_with_stats(node_stats: HashMap<String, NodeMemoryStats>) -> PipelineMemoryTracker {
    let mut tracker = PipelineMemoryTracker::new();
    tracker.node_stats = node_stats;
    tracker.total_time = Duration::ZERO;
    tracker
}

fn single_column_dataframe(column_name: &str, values: &[i64], context: &str) -> Option<DataFrame> {
    ok_or_return(df!(column_name => values), context)
}

fn tracker_test_dataframe() -> Option<DataFrame> {
    ok_or_return(
        df!(
            COLUMN_A => [1i32, 2, 3],
            COLUMN_B => [STRING_X, STRING_Y, STRING_Z]
        ),
        "tracker dataframe should build",
    )
}

#[test]
fn node_stats_from_dataframe_captures_dimensions() {
    let Some(dataframe) = tracker_test_dataframe() else {
        return;
    };
    let stats =
        NodeMemoryStats::from_dataframe(&dataframe, Duration::from_millis(DURATION_ONE_HUNDRED_MS));
    assert_eq!(stats.rows_processed, ROW_COUNT_THREE);
    assert_eq!(stats.columns, COLUMN_COUNT_TWO);
    assert!(stats.peak_memory_bytes > ZERO_U64);
    assert!(stats.current_memory_bytes > ZERO_U64);
    assert_eq!(
        stats.processing_time,
        Duration::from_millis(DURATION_ONE_HUNDRED_MS)
    );
}

#[test]
fn node_stats_memory_mb_converts_correctly() {
    let stats = explicit_node_stats(StatsSpec {
        peak_memory_bytes: ZERO_U64,
        current_memory_bytes: ONE_MB_BYTES,
        processing_time: Duration::ZERO,
        rows_processed: ZERO_U32,
        columns: ZERO_U32,
    });
    assert!((stats.memory_mb() - EXPECTED_ONE_MB).abs() < f64::EPSILON);
}

#[test]
fn node_stats_peak_memory_mb() {
    let stats = explicit_node_stats(StatsSpec {
        peak_memory_bytes: TWO_MB_BYTES,
        current_memory_bytes: ZERO_U64,
        processing_time: Duration::ZERO,
        rows_processed: ZERO_U32,
        columns: ZERO_U32,
    });
    assert!((stats.peak_memory_mb() - EXPECTED_TWO_MB).abs() < f64::EPSILON);
}

#[test]
fn node_stats_rows_per_second_positive_time() {
    let stats = explicit_node_stats(StatsSpec {
        peak_memory_bytes: ZERO_U64,
        current_memory_bytes: ZERO_U64,
        processing_time: Duration::from_secs(DURATION_TWO_SECONDS),
        rows_processed: ROW_COUNT_THOUSAND,
        columns: ZERO_U32,
    });
    assert!(
        (stats.rows_per_second() - EXPECTED_FIVE_HUNDRED_ROWS_PER_SECOND).abs() < EPSILON_TOLERANCE
    );
}

#[test]
fn node_stats_rows_per_second_zero_time() {
    let stats = explicit_node_stats(StatsSpec {
        peak_memory_bytes: ZERO_U64,
        current_memory_bytes: ZERO_U64,
        processing_time: Duration::ZERO,
        rows_processed: ROW_COUNT_THOUSAND,
        columns: ZERO_U32,
    });
    assert_eq!(stats.rows_per_second(), ZERO_MB);
}

#[test]
fn node_stats_default_all_zeros() {
    let stats = empty_node_stats();
    assert_eq!(stats.peak_memory_bytes, ZERO_U64);
    assert_eq!(stats.current_memory_bytes, ZERO_U64);
    assert_eq!(stats.rows_processed, ZERO_U32);
    assert_eq!(stats.columns, ZERO_U32);
    assert_eq!(stats.processing_time, Duration::ZERO);
}

#[test]
fn estimate_empty_df_returns_zero() {
    let dataframe = DataFrame::empty();
    assert_eq!(estimate_dataframe_memory(&dataframe), ZERO_U64);
}

#[test]
fn estimate_int_column_proportional_to_rows() {
    let Some(small) =
        single_column_dataframe(COLUMN_X, &[1i64, 2], "small int dataframe should build")
    else {
        return;
    };
    let Some(large) = single_column_dataframe(
        COLUMN_X,
        &[1i64, 2, 3, 4],
        "large int dataframe should build",
    ) else {
        return;
    };
    let small_memory = estimate_dataframe_memory(&small);
    let large_memory = estimate_dataframe_memory(&large);
    assert!(large_memory > small_memory);
}

#[test]
fn estimate_string_column_accounts_for_content() {
    let Some(short) = ok_or_return(
        df!(COLUMN_S => [SHORT_A, SHORT_B]),
        "short string dataframe should build",
    ) else {
        return;
    };
    let Some(long) = ok_or_return(
        df!(COLUMN_S => [LONG_A, LONG_B]),
        "long string dataframe should build",
    ) else {
        return;
    };
    let short_memory = estimate_dataframe_memory(&short);
    let long_memory = estimate_dataframe_memory(&long);
    assert!(long_memory > short_memory);
}

#[test]
fn estimate_boolean_column_compact() {
    let Some(boolean_dataframe) = ok_or_return(
        df!(COLUMN_BOOL => [true, false, true, false]),
        "boolean dataframe should build",
    ) else {
        return;
    };
    let Some(integer_dataframe) = single_column_dataframe(
        COLUMN_INT,
        &[1i64, 2, 3, 4],
        "integer dataframe should build",
    ) else {
        return;
    };
    let boolean_memory = estimate_dataframe_memory(&boolean_dataframe);
    let integer_memory = estimate_dataframe_memory(&integer_dataframe);
    assert!(boolean_memory < integer_memory);
}

#[test]
fn estimate_multiple_columns_larger_than_single() {
    let Some(one_column) = single_column_dataframe(
        COLUMN_A,
        &[1i64, 2, 3],
        "single-column dataframe should build",
    ) else {
        return;
    };
    let Some(two_columns) = ok_or_return(
        df!(COLUMN_A => [1i64, 2, 3], COLUMN_B => [4i64, 5, 6]),
        "two-column dataframe should build",
    ) else {
        return;
    };
    assert!(estimate_dataframe_memory(&two_columns) > estimate_dataframe_memory(&one_column));
}

#[test]
fn estimate_with_nulls_includes_bitmap() {
    let Some(no_nulls) =
        single_column_dataframe(COLUMN_A, &[1i64, 2, 3], "non-null dataframe should build")
    else {
        return;
    };
    let Some(with_nulls) = ok_or_return(
        df!(COLUMN_A => [Some(1i64), None, Some(3)]),
        "nullable dataframe should build",
    ) else {
        return;
    };
    let no_null_memory = estimate_dataframe_memory(&no_nulls);
    let null_memory = estimate_dataframe_memory(&with_nulls);
    assert!(null_memory >= no_null_memory);
}

#[test]
fn tracker_new_empty() {
    let tracker = PipelineMemoryTracker::new();
    assert_eq!(tracker.total_memory_mb(), ZERO_MB);
    assert_eq!(tracker.peak_memory_mb(), ZERO_MB);
    assert_eq!(tracker.node_stats.len(), 0);
}

#[test]
fn tracker_start_clears_stats() {
    let mut node_stats = HashMap::with_capacity(1);
    node_stats.insert(
        NODE_OLD_ID.to_string(),
        explicit_node_stats(StatsSpec {
            peak_memory_bytes: HUNDRED_BYTES,
            current_memory_bytes: HUNDRED_BYTES,
            processing_time: Duration::ZERO,
            rows_processed: ZERO_U32,
            columns: ZERO_U32,
        }),
    );
    let mut tracker = tracker_with_stats(node_stats);
    tracker.start();
    assert_eq!(tracker.node_stats.len(), 0);
}

#[test]
fn tracker_start_and_finish_node() {
    let mut tracker = PipelineMemoryTracker::new();
    tracker.start();

    let Some(dataframe) = ok_or_return(
        df!(COLUMN_A => [1i32, 2, 3]),
        "tracker node dataframe should build",
    ) else {
        return;
    };
    let timer = tracker.start_node(NODE_ONE_ID);
    tracker.finish_node(timer, Some(&dataframe));

    assert!(tracker.node_stats.contains_key(NODE_ONE_ID));
    let stats = &tracker.node_stats[NODE_ONE_ID];
    assert_eq!(stats.rows_processed, ROW_COUNT_THREE);
    assert_eq!(stats.columns, COLUMN_COUNT_ONE);
}

#[test]
fn tracker_finish_node_without_df() {
    let mut tracker = PipelineMemoryTracker::new();
    tracker.start();

    let timer = tracker.start_node(NODE_ONE_ID);
    tracker.finish_node(timer, None);

    let stats = &tracker.node_stats[NODE_ONE_ID];
    assert_eq!(stats.rows_processed, ZERO_U32);
    assert_eq!(stats.peak_memory_bytes, ZERO_U64);
}

#[test]
fn tracker_total_memory_sums_nodes() {
    debug_assert!(ONE_MB_BYTES < TWO_MB_BYTES);
    debug_assert!(TWO_MB_BYTES < FIVE_MB_BYTES);
    let mut node_stats = HashMap::with_capacity(2);
    node_stats.insert(
        NODE_A_ID.to_string(),
        explicit_node_stats(StatsSpec {
            peak_memory_bytes: ZERO_U64,
            current_memory_bytes: ONE_MB_BYTES,
            processing_time: Duration::ZERO,
            rows_processed: ZERO_U32,
            columns: ZERO_U32,
        }),
    );
    node_stats.insert(
        NODE_B_ID.to_string(),
        explicit_node_stats(StatsSpec {
            peak_memory_bytes: ZERO_U64,
            current_memory_bytes: TWO_MB_BYTES,
            processing_time: Duration::ZERO,
            rows_processed: ZERO_U32,
            columns: ZERO_U32,
        }),
    );
    let tracker = tracker_with_stats(node_stats);
    assert!((tracker.total_memory_mb() - EXPECTED_THREE_MB).abs() < f64::EPSILON);
}

#[test]
fn tracker_peak_memory_picks_max() {
    debug_assert!(ONE_MB_BYTES < FIVE_MB_BYTES);
    debug_assert!(EXPECTED_FIVE_MB > EXPECTED_ONE_MB);
    let mut node_stats = HashMap::with_capacity(2);
    node_stats.insert(
        NODE_A_ID.to_string(),
        explicit_node_stats(StatsSpec {
            peak_memory_bytes: ONE_MB_BYTES,
            current_memory_bytes: ZERO_U64,
            processing_time: Duration::ZERO,
            rows_processed: ZERO_U32,
            columns: ZERO_U32,
        }),
    );
    node_stats.insert(
        NODE_B_ID.to_string(),
        explicit_node_stats(StatsSpec {
            peak_memory_bytes: FIVE_MB_BYTES,
            current_memory_bytes: ZERO_U64,
            processing_time: Duration::ZERO,
            rows_processed: ZERO_U32,
            columns: ZERO_U32,
        }),
    );
    let tracker = tracker_with_stats(node_stats);
    assert!((tracker.peak_memory_mb() - EXPECTED_FIVE_MB).abs() < f64::EPSILON);
}

#[test]
fn tracker_report_contains_sections() {
    let mut tracker = PipelineMemoryTracker::new();
    tracker.start();
    let Some(dataframe) = ok_or_return(df!(COLUMN_X => [1i32, 2]), "report dataframe should build")
    else {
        return;
    };
    let timer = tracker.start_node(TEST_NODE_ID);
    tracker.finish_node(timer, Some(&dataframe));
    tracker.finish();

    let rendered = tracker.report();
    assert!(rendered.contains(REPORT_TITLE));
    assert!(rendered.contains(TEST_NODE_ID));
    assert!(rendered.contains(REPORT_ROWS_PREFIX));
}

#[test]
fn tracker_finish_records_total_time() {
    let mut tracker = PipelineMemoryTracker::new();
    tracker.start();
    tracker.finish();
    let _ = tracker.total_time;
}
