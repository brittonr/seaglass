use super::*;
use polars::prelude::{col, lit, Column, DataFrame};

fn test_df() -> DataFrame {
    DataFrame::new(
        4,
        vec![
            Column::new("name".into(), &["Alice", "Bob", "Carol", "Dave"]),
            Column::new("age".into(), &[30i64, 17, 25, 15]),
            Column::new("city".into(), &["NYC", "LA", "NYC", "LA"]),
        ],
    )
    .unwrap()
}

#[test]
fn basic_split() {
    let df = test_df();
    let expr = col("age").gt_eq(lit(18));
    let (matched, unmatched) = apply_conditional_split(&df, expr).unwrap();
    assert_eq!(matched.height(), 2); // Alice(30), Carol(25)
    assert_eq!(unmatched.height(), 2); // Bob(17), Dave(15)
    assert_eq!(
        matched.height().saturating_add(unmatched.height()),
        df.height()
    );
}

#[test]
fn all_match() {
    let df = test_df();
    let expr = col("age").gt(lit(0));
    let (matched, unmatched) = apply_conditional_split(&df, expr).unwrap();
    assert_eq!(matched.height(), 4);
    assert_eq!(unmatched.height(), 0);
}

#[test]
fn none_match() {
    let df = test_df();
    let expr = col("age").gt(lit(100));
    let (matched, unmatched) = apply_conditional_split(&df, expr).unwrap();
    assert_eq!(matched.height(), 0);
    assert_eq!(unmatched.height(), 4);
}

#[test]
fn empty_input() {
    let df = DataFrame::new(0, vec![Column::new("x".into(), Vec::<i64>::new())]).unwrap();
    let expr = col("x").gt(lit(0));
    let (matched, unmatched) = apply_conditional_split(&df, expr).unwrap();
    assert_eq!(matched.height(), 0);
    assert_eq!(unmatched.height(), 0);
}

#[test]
fn null_handling() {
    // Rows with null condition values go to unmatched
    let ages = Column::new("age".into(), &[Some(30i64), None, Some(15), None]);
    let df = DataFrame::new(4, vec![ages]).unwrap();
    let expr = col("age").gt_eq(lit(18));
    let (matched, unmatched) = apply_conditional_split(&df, expr).unwrap();
    assert_eq!(matched.height(), 1); // Only age=30 matches
    assert_eq!(unmatched.height(), 3); // age=15, two nulls
}

#[test]
fn string_condition() {
    let df = test_df();
    let expr = col("city").eq(lit("NYC"));
    let (matched, unmatched) = apply_conditional_split(&df, expr).unwrap();
    assert_eq!(matched.height(), 2); // Alice, Carol
    assert_eq!(unmatched.height(), 2); // Bob, Dave
}

#[test]
fn preserves_row_count() {
    let df = test_df();
    let expr = col("age").gt(lit(20));
    let (matched, unmatched) = apply_conditional_split(&df, expr).unwrap();
    assert_eq!(
        matched.height().saturating_add(unmatched.height()),
        df.height()
    );
}

#[test]
fn registry_metadata() {
    let t = ConditionalSplitTransformation;
    let meta = t.metadata();
    assert_eq!(meta.name, "ConditionalSplit");
    assert_eq!(
        meta.category,
        seaglass_registry_model::TransformationCategory::Data
    );
    assert!(!meta.parameters.is_empty());
}

fn make_args(where_clause: Option<&str>) -> seaglass_registry_model::TransformationArgs {
    seaglass_registry_model::TransformationArgs {
        column: String::new(),
        params: HashMap::new(),
        where_clause: where_clause.map(|s| s.to_string()),
    }
}

#[test]
fn registry_execute_empty_clause_errors() {
    let t = ConditionalSplitTransformation;
    assert!(t.execute(&make_args(Some(""))).is_err());
}

#[test]
fn registry_execute_missing_clause_errors() {
    let t = ConditionalSplitTransformation;
    assert!(t.execute(&make_args(None)).is_err());
}
