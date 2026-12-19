#[cfg(test)]
mod tests {
    use super::*;

    fn parse(sql: &str) -> sqlparser::ast::Expr {
        crate::engine::sqlparser_bridge::parse_expression(sql)
            .expect("parse expression")
            .into_sqlparser_expr()
    }

    #[test]
    fn translate_accepts_in_budget_expression() {
        let expr = parse("a + 1");

        let translated = translate_with_limits(
            &expr,
            TranslationLimits {
                max_depth: 8,
                max_nodes: 8,
                max_in_list_items: 8,
            },
        );

        assert!(translated.is_ok());
    }

    #[test]
    fn audited_functions_translate_or_fail_closed() {
        for sql in [
            "UPPER(name)",
            "LOWER(name)",
            "LENGTH(name)",
            "LTRIM(name)",
            "RTRIM(name)",
            "REPLACE(name, 'a', 'b')",
            "CONCAT(first, last)",
            "ABS(amount)",
            "ROUND(amount)",
            "SQRT(amount)",
            "POWER(amount, 2)",
            "SUM(amount)",
            "AVG(amount)",
            "MIN(amount)",
            "MAX(amount)",
            "STDDEV(amount)",
            "VARIANCE(amount)",
            "MEDIAN(amount)",
            "YEAR(created_at)",
            "MONTH(created_at)",
            "DAY(created_at)",
            "HOUR(created_at)",
            "MINUTE(created_at)",
            "SECOND(created_at)",
            "COALESCE(name, fallback)",
        ] {
            let expr = parse(sql);
            let translated = translate(&expr);
            assert!(
                translated.is_ok(),
                "expected {sql} to translate, got {translated:?}"
            );
        }
    }

    #[test]
    fn time_dependent_functions_require_explicit_context() {
        let now_expr = parse("NOW()");
        let current_date_expr = parse("CURRENT_DATE");

        assert!(translate(&now_expr).is_err());
        assert!(translate(&current_date_expr).is_err());

        let now = chrono::DateTime::parse_from_rfc3339("2026-05-08T00:00:00Z")
            .expect("fixed timestamp")
            .with_timezone(&chrono::Utc);
        assert!(translate_at(&now_expr, now).is_ok());
        assert!(translate_at(&current_date_expr, now).is_ok());
    }

    #[test]
    fn clock_precision_helpers_reject_extra_ast_arguments_instead_of_ignoring_them() {
        use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, Value};
        let now = chrono::DateTime::parse_from_rfc3339("2026-05-08T00:00:00Z")
            .expect("fixed timestamp").with_timezone(&chrono::Utc);
        for name in ["CURRENT_TIMESTAMP", "LOCALTIMESTAMP", "CURRENT_TIME", "LOCALTIME"] {
            let mut expression = parse(&format!("{name}(3)"));
            let Expr::Function(function) = &mut expression else { panic!("expected clock function") };
            function.args.push(FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Value(Value::Number("9".to_string(), false)))));
            assert!(matches!(translate_at(&expression, now), Err(ExpressionError::InvalidArgumentCount { expected: 1, actual: 2, .. })), "{name}");
        }
    }

    #[test]
    fn distinct_window_aggregates_without_a_distinct_form_are_refused() {
        let expr = parse("MEDIAN(DISTINCT salary) OVER ()");
        match translate(&expr) {
            Err(ExpressionError::UnsupportedOperation(message)) => {
                assert!(message.contains("DISTINCT"), "got {message}");
            }
            other => panic!("expected DISTINCT refusal, got {other:?}"),
        }
    }

    #[test]
    fn window_helpers_refuse_unsupported_windows() {
        for sql in [
            "LAST_VALUE(salary) OVER (ORDER BY name, id RANGE BETWEEN 1 PRECEDING AND 1 FOLLOWING)",
            "NTH_VALUE(salary, 2) OVER (ORDER BY name, id RANGE 1 PRECEDING)",
            "SUM(salary) OVER (ORDER BY name, id RANGE BETWEEN 1 PRECEDING AND CURRENT ROW)",
            "MEDIAN(salary) OVER (ORDER BY name)",
        ] {
            let expr = parse(sql);
            match translate(&expr) {
                Err(ExpressionError::FeatureNotSupported(message)) => {
                    assert!(
                        message.contains("current SQL engine"),
                        "expected current-engine diagnostic for {sql}, got {message}"
                    );
                }
                other => {
                    panic!("expected {sql} to fail closed, got {other:?}");
                }
            }
        }
    }

    #[test]
    fn mod_rejects_a_literal_zero_divisor() {
        let expr = parse("MOD(7, 0)");
        match translate(&expr) {
            Err(ExpressionError::UnsupportedOperation(message)) => {
                assert!(
                    message.contains("Modulo by zero"),
                    "expected a zero-divisor diagnostic, got {message}"
                );
            }
            other => panic!("expected MOD with zero to fail closed, got {other:?}"),
        }
    }


    #[test]
    fn split_part_allows_an_empty_literal_separator() {
        let sql = "SPLIT_PART(name, '', 1)";
        let expr = parse(sql);
        assert!(translate(&expr).is_ok(), "expected {sql} to split into characters");
    }

    #[test]
    fn registry_only_functions_fail_closed() {
        let registry = crate::engine::function_registry::all_functions();
        for (registry_name, sql) in [
            ("row_number", "ROW_NUMBER()"),
            ("lag", "LAG(amount)"),
        ] {
            assert!(
                registry.contains_key(registry_name),
                "{registry_name} must stay registered for autocomplete/planned metadata"
            );
            let expr = parse(sql);
            match translate(&expr) {
                Err(ExpressionError::FeatureNotSupported(message)) => {
                    assert!(
                        message.contains("current SQL engine"),
                        "expected current-engine diagnostic for {sql}, got {message}"
                    );
                }
                other => {
                    panic!("expected {sql} to fail closed with FeatureNotSupported, got {other:?}");
                }
            }
        }
    }

    #[test]
    fn translate_rejects_deep_ast_before_polars_translation() {
        let expr = parse("((((a))))");

        let translated = translate_with_limits(
            &expr,
            TranslationLimits {
                max_depth: 2,
                max_nodes: 32,
                max_in_list_items: 32,
            },
        );

        assert_eq!(translated, Err(ExpressionError::RecursionDepthExceeded(2)));
    }

    #[test]
    fn translate_rejects_expression_node_budget() {
        let expr = parse("a + b + c + d");

        let translated = translate_with_limits(
            &expr,
            TranslationLimits {
                max_depth: 16,
                max_nodes: 3,
                max_in_list_items: 16,
            },
        );

        match translated {
            Err(ExpressionError::TooManyItems { item_type, max, .. }) => {
                assert_eq!(item_type, "SQL expression nodes");
                assert_eq!(max, 3);
            }
            other => panic!("expected node budget error, got {other:?}"),
        }
    }

    #[test]
    fn translate_accepts_in_budget_in_list() {
        let expr = parse("a IN (1, 2, 3)");

        let translated = translate_with_limits(
            &expr,
            TranslationLimits {
                max_depth: 8,
                max_nodes: 8,
                max_in_list_items: 3,
            },
        );

        assert!(translated.is_ok());
    }

    #[test]
    fn translate_rejects_in_list_expansion_budget_before_lowering() {
        let expr = parse("a IN (1, 2, 3)");

        let translated = translate_with_limits(
            &expr,
            TranslationLimits {
                max_depth: 8,
                max_nodes: 32,
                max_in_list_items: 2,
            },
        );

        match translated {
            Err(ExpressionError::TooManyItems {
                item_type,
                count,
                max,
            }) => {
                assert_eq!(item_type, "SQL IN-list items");
                assert_eq!(count, 3);
                assert_eq!(max, 2);
            }
            other => panic!("expected IN-list budget error, got {other:?}"),
        }
    }
}
