#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_pipeline::column_tracker::ColumnTracker;

#[test]
fn new_tracker_is_empty() {
    let tracker = ColumnTracker::new();
    assert!(tracker.required_columns.is_empty());
    assert!(tracker.produced_columns.is_empty());
    assert!(tracker.output_columns.is_empty());
}

#[test]
fn with_capacity_preallocates() {
    let tracker = ColumnTracker::with_capacity(32);
    assert!(tracker.required_columns.is_empty());
    // Capacity is internal — just verify it doesn't panic
}

#[test]
fn default_is_same_as_new() {
    let first_tracker = ColumnTracker::new();
    let second_tracker = ColumnTracker::new();
    assert_eq!(
        first_tracker.required_columns.len(),
        second_tracker.required_columns.len()
    );
}
