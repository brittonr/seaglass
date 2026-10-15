#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
use seaglass_viewmodel::display::aggregation_logic::*;

struct AggSpec<'a> {
    col: &'a str,
    func: &'a str,
}

fn agg_config(spec: AggSpec<'_>) -> AggregationConfig {
    AggregationConfig {
        column: spec.col.to_string(),
        function: spec.func.to_string(),
        alias: compute_auto_alias(AggregationAliasInput {
            column: spec.col,
            function: spec.func,
        }),
    }
}

fn column_gen() -> impl hegel::Generator<String> {
    sampled_from(vec![
        "revenue".to_string(),
        "price".to_string(),
        "quantity".to_string(),
        "total".to_string(),
        "*".to_string(),
    ])
}

fn func_gen() -> impl hegel::Generator<String> {
    sampled_from(vec![
        "sum".to_string(),
        "avg".to_string(),
        "min".to_string(),
        "max".to_string(),
        "count".to_string(),
    ])
}

// ---------- add_aggregation properties ----------

#[hegel::test]
fn add_increases_length_by_one(tc: TestCase) {
    let count = tc.draw(integers::<usize>().min_value(0).max_value(20));
    let aggs: Vec<AggregationConfig> = (0..count)
        .map(|_| {
            let col = tc.draw(column_gen());
            let func = tc.draw(func_gen());
            agg_config(AggSpec {
                col: &col,
                func: &func,
            })
        })
        .collect();

    let col = tc.draw(column_gen());
    let result = add_aggregation(&aggs, &col);

    assert_eq!(
        result.len(),
        aggs.len().saturating_add(1),
        "add should increase length by 1"
    );
}

// ---------- remove_aggregation properties ----------

#[hegel::test]
fn remove_valid_decreases_length_by_one(tc: TestCase) {
    let count = tc.draw(integers::<u64>().min_value(1).max_value(20));
    let aggs: Vec<AggregationConfig> = (0..count)
        .map(|_| {
            let col = tc.draw(column_gen());
            let func = tc.draw(func_gen());
            agg_config(AggSpec {
                col: &col,
                func: &func,
            })
        })
        .collect();

    let idx = tc.draw(
        integers::<u64>()
            .min_value(0)
            .max_value(count.saturating_sub(1)),
    );
    let result = remove_aggregation(&aggs, idx);
    assert!(result.is_some(), "remove at valid index should succeed");
    let Some(result) = result else {
        return;
    };

    assert_eq!(
        result.len(),
        aggs.len().saturating_sub(1),
        "remove should decrease length by 1"
    );
}

#[hegel::test]
fn remove_out_of_bounds_returns_none(tc: TestCase) {
    let count = tc.draw(integers::<u64>().min_value(0).max_value(20));
    let aggs: Vec<AggregationConfig> = (0..count)
        .map(|_| {
            agg_config(AggSpec {
                col: "x",
                func: "sum",
            })
        })
        .collect();

    let result = remove_aggregation(&aggs, count);
    assert!(result.is_none(), "remove at len() should return None");

    let result2 = remove_aggregation(&aggs, count.saturating_add(10));
    assert!(result2.is_none(), "remove past end should return None");
}

// ---------- serialize/parse roundtrip ----------

#[hegel::test]
fn serialize_parse_roundtrip(tc: TestCase) {
    let count = tc.draw(integers::<usize>().min_value(1).max_value(10));
    let aggs: Vec<AggregationConfig> = (0..count)
        .map(|_| {
            let col = tc.draw(column_gen());
            let func = tc.draw(func_gen());
            agg_config(AggSpec {
                col: &col,
                func: &func,
            })
        })
        .collect();

    let json_result = serialize_aggregations(&aggs);
    assert!(json_result.is_ok(), "serialize should succeed");
    let Ok(json) = json_result else {
        return;
    };
    let parsed = parse_aggregations(&json);

    assert_eq!(parsed.len(), aggs.len(), "roundtrip should preserve count");
    for (i, (original, restored)) in aggs.iter().zip(parsed.iter()).enumerate() {
        assert_eq!(
            original.column, restored.column,
            "column mismatch at index {i}"
        );
        assert_eq!(
            original.function, restored.function,
            "function mismatch at index {i}"
        );
        assert_eq!(
            original.alias, restored.alias,
            "alias mismatch at index {i}"
        );
    }
}

// ---------- parse fallback ----------

#[hegel::test]
fn parse_always_returns_nonempty(tc: TestCase) {
    let input = tc.draw(text().min_size(0).max_size(100));
    let result = parse_aggregations(&input);
    assert!(
        !result.is_empty(),
        "parse should always return at least 1 element"
    );
}

// ---------- update_aggregation_column properties ----------

#[hegel::test]
fn update_column_preserves_length(tc: TestCase) {
    let count = tc.draw(integers::<u64>().min_value(1).max_value(10));
    let aggs: Vec<AggregationConfig> = (0..count)
        .map(|_| {
            let col = tc.draw(column_gen());
            let func = tc.draw(func_gen());
            agg_config(AggSpec {
                col: &col,
                func: &func,
            })
        })
        .collect();

    let idx = tc.draw(
        integers::<u64>()
            .min_value(0)
            .max_value(count.saturating_sub(1)),
    );
    let new_col = tc.draw(column_gen());
    let result = update_aggregation_column(&aggs, idx, &new_col);
    assert!(result.is_some(), "update at valid index should succeed");
    let Some(result) = result else {
        return;
    };

    assert_eq!(result.len(), aggs.len(), "update should preserve length");
    let idx_result = usize::try_from(idx);
    assert!(idx_result.is_ok(), "test index fits usize");
    let Ok(idx) = idx_result else {
        return;
    };
    assert_eq!(result[idx].column, new_col, "column should be updated");
}

#[hegel::test]
fn update_column_out_of_bounds_returns_none(tc: TestCase) {
    let count = tc.draw(integers::<u64>().min_value(0).max_value(10));
    let aggs: Vec<AggregationConfig> = (0..count)
        .map(|_| {
            agg_config(AggSpec {
                col: "x",
                func: "sum",
            })
        })
        .collect();

    let result = update_aggregation_column(&aggs, count, "y");
    assert!(result.is_none());
}
