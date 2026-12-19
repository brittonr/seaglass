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
fn null_condition_rows_stay_unmatched_in_input_order() {
    // The input also carries a column named like the internal mask to prove
    // the split never mixes its mask into the data.
    let df = DataFrame::new(
        5,
        vec![
            Column::new("id".into(), &[0i64, 1, 2, 3, 4]),
            Column::new("age".into(), &[Some(30i64), None, Some(15), None, Some(40)]),
            Column::new(SPLIT_MASK_COLUMN.into(), &["a", "b", "c", "d", "e"]),
        ],
    )
    .unwrap();
    let (matched, unmatched) = apply_conditional_split(&df, col("age").gt_eq(lit(18))).unwrap();

    let ids = |frame: &DataFrame| -> Vec<i64> {
        frame
            .column("id")
            .unwrap()
            .i64()
            .unwrap()
            .into_no_null_iter()
            .collect()
    };
    assert_eq!(ids(&matched), [0, 4]);
    assert_eq!(ids(&unmatched), [1, 2, 3]);
    for output in [&matched, &unmatched] {
        assert_eq!(output.get_column_names(), df.get_column_names());
        assert_eq!(output.dtypes(), df.dtypes());
    }
    let unmatched_tags = unmatched.column(SPLIT_MASK_COLUMN).unwrap().str().unwrap();
    assert_eq!(unmatched_tags.get(0), Some("b"));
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

#[test]
fn conditional_split_requires_exactly_one_condition_source() {
    let missing = ConditionalSplitTransformation
        .validate_params(&HashMap::new())
        .expect_err("a split requires a condition");
    assert!(missing.to_string().contains("is required"), "{missing}");

    let both = ConditionalSplitTransformation
        .validate_params(&HashMap::from([
            ("condition".to_string(), "age > 18".to_string()),
            ("where_clause".to_string(), "age > 21".to_string()),
        ]))
        .expect_err("two condition sources are ambiguous");
    assert!(both.to_string().contains("cannot be combined"), "{both}");

    ConditionalSplitTransformation
        .validate_params(&HashMap::from([(
            "where_clause".to_string(),
            "age > 18".to_string(),
        )]))
        .expect("the where_clause alias is accepted");
}

#[test]
fn conditional_split_rejects_unknown_params() {
    let error = ConditionalSplitTransformation
        .validate_params(&HashMap::from([
            ("condition".to_string(), "age > 18".to_string()),
            ("bogus".to_string(), "1".to_string()),
        ]))
        .expect_err("ConditionalSplit rejects unknown parameters");
    assert!(error.to_string().contains("bogus"), "{error}");

    ConditionalSplitTransformation
        .validate_params(&HashMap::from([
            ("condition".to_string(), "age > 18".to_string()),
            ("label_matched".to_string(), "adults".to_string()),
        ]))
        .expect("declared labels remain accepted");
}
