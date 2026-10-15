#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_pipeline::executor::aggregate_parser::contains_aggregate_expression;

#[test]
fn sum_with_group_by_is_aggregate() {
    assert!(contains_aggregate_expression(
        "SUM(amount) GROUP BY category"
    ));
}

#[test]
fn count_with_group_by_is_aggregate() {
    assert!(contains_aggregate_expression("COUNT(*) GROUP BY status"));
}

#[test]
fn avg_with_group_by_is_aggregate() {
    assert!(contains_aggregate_expression("AVG(price) GROUP BY region"));
}

#[test]
fn agg_without_group_by_not_aggregate() {
    assert!(!contains_aggregate_expression("SUM(amount)"));
}

#[test]
fn group_by_without_agg_not_aggregate() {
    assert!(!contains_aggregate_expression("name GROUP BY city"));
}

#[test]
fn simple_expression_not_aggregate() {
    assert!(!contains_aggregate_expression("price > 10"));
}

#[test]
fn empty_not_aggregate() {
    assert!(!contains_aggregate_expression(""));
}

#[test]
fn case_insensitive_agg() {
    assert!(contains_aggregate_expression("sum(x) group by y"));
}

#[test]
fn multiple_agg_functions() {
    assert!(contains_aggregate_expression(
        "SUM(a) + COUNT(b) GROUP BY c"
    ));
}
