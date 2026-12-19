#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for finance domain validation library (stdlib/validations_finance.ncl).

use seaglass_config_nickel::evaluator::evaluate_str;
use serde_json::Value;
use std::fmt::Display;

fn must_ok<T, E: Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

#[test]
fn finance_rules_quote_sql_identifiers_in_both_stdlib_mirrors() {
    let source = r#"
      let F = import "validations_finance.ncl" in
      {
        positive = (F.positive_amount "Total Amount").expression,
        non_negative = (F.non_negative "order").expression,
        balanced = (F.balanced "debit\"net" "credit").expression,
        simple = (F.positive_amount "debit").expression,
      }
    "#;
    let nickel: Value = must_ok(evaluate_str(source), "evaluate finance validation helpers");
    let config: Value = must_ok(
        seaglass_config_nickel::evaluate_str(source),
        "evaluate config finance validation helpers",
    );
    for value in [&nickel, &config] {
        assert_eq!(value["positive"], "\"Total Amount\" > 0");
        assert_eq!(value["non_negative"], "\"order\" >= 0");
        assert_eq!(value["balanced"], "ABS(\"debit\"\"net\" - credit) < 0.01");
        assert_eq!(value["simple"], "debit > 0");
    }
}

#[test]
fn custom_rule_rejects_missing_or_invalid_authored_details() {
    for details in [
        r#"{ description = "Check ID" }"#,
        r#"{ mode = "warn" }"#,
        r#"{ mode = 2, description = "Check ID" }"#,
        r#"{ mode = "warn", description = "Check ID", tags = [42] }"#,
        r#"{ mode = "warn", description = "Check ID", extra = true }"#,
    ] {
        let source = format!(
            r#"let V = import "validations.ncl" in
            V.rule "positive_id" "id > 0" "ID must be positive" {details}"#
        );
        let nickel: Result<Value, _> = evaluate_str(&source);
        let config: Result<Value, _> = seaglass_config_nickel::evaluate_str(&source);
        assert!(nickel.is_err(), "Nickel helper accepted invalid details: {details}");
        assert!(config.is_err(), "config helper accepted invalid details: {details}");
    }
}
