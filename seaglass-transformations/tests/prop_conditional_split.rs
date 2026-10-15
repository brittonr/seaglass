#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
use polars::prelude::*;
use seaglass_transform_polars::data_registry::conditional_split::apply_conditional_split;

/// Generate a DataFrame with random i64 values in a "val" column.
fn gen_dataframe(tc: &TestCase) -> Option<DataFrame> {
    let row_count = tc.draw(integers::<u32>().min_value(0).max_value(200));
    let row_count_result = usize::try_from(row_count);
    assert!(row_count_result.is_ok(), "row count should fit usize");
    let Ok(row_count) = row_count_result else {
        return None;
    };
    let values: Vec<i64> = (0..row_count)
        .map(|_| tc.draw(integers::<i64>().min_value(-100).max_value(100)))
        .collect();
    let data_frame_result = DataFrame::new(row_count, vec![Column::new("val".into(), &values)]);
    assert!(
        data_frame_result.is_ok(),
        "conditional split fixture should build"
    );
    data_frame_result.ok()
}

/// Pick a comparison threshold for the condition.
fn gen_threshold(tc: &TestCase) -> i64 {
    tc.draw(integers::<i64>().min_value(-100).max_value(100))
}

#[ignore = "reserved for opt-in CI property coverage"]
#[hegel::test(test_cases = 200)]
fn split_preserves_total_row_count(tc: TestCase) {
    let Some(df) = gen_dataframe(&tc) else {
        return;
    };
    let threshold = gen_threshold(&tc);
    let condition = col("val").gt_eq(lit(threshold));

    let split_result = apply_conditional_split(&df, condition);
    assert!(split_result.is_ok(), "conditional split should succeed");
    let Ok((matched, unmatched)) = split_result else {
        return;
    };

    let output_row_count = matched.height().saturating_add(unmatched.height());
    assert_eq!(
        output_row_count,
        df.height(),
        "Split must preserve total row count: {} matched + {} unmatched != {} input (threshold={})",
        matched.height(),
        unmatched.height(),
        df.height(),
        threshold,
    );
}

#[ignore = "reserved for opt-in CI property coverage"]
#[hegel::test(test_cases = 100)]
fn split_preserves_schema(tc: TestCase) {
    let Some(df) = gen_dataframe(&tc) else {
        return;
    };
    let threshold = gen_threshold(&tc);
    let condition = col("val").gt_eq(lit(threshold));

    let split_result = apply_conditional_split(&df, condition);
    assert!(split_result.is_ok(), "conditional split should succeed");
    let Ok((matched, unmatched)) = split_result else {
        return;
    };

    assert_eq!(
        matched.schema(),
        df.schema(),
        "matched schema should equal input"
    );
    assert_eq!(
        unmatched.schema(),
        df.schema(),
        "unmatched schema should equal input"
    );
}
