type AdapterValue = crate::adapters::AdapterValue;
type HashMap<K, V> = std::collections::HashMap<K, V>;
type ValidationAdapter = super::ValidationAdapter;

fn row_with_name(value: &str) -> HashMap<String, AdapterValue> {
    HashMap::from([("name".to_string(), AdapterValue::String(value.to_string()))])
}

#[test]
fn like_treats_regex_metacharacters_as_literals() {
    let adapter = ValidationAdapter::new();
    let is_literal_match = adapter
        .validate_row("name LIKE 'a.c[1]'", &row_with_name("a.c[1]"))
        .expect("literal regex metacharacters should evaluate");
    let is_regex_wildcard_match = adapter
        .validate_row("name LIKE 'a.c[1]'", &row_with_name("abc1"))
        .expect("literal regex metacharacters should not create invalid regex");

    assert!(is_literal_match);
    assert!(!is_regex_wildcard_match);
}

#[test]
fn like_preserves_percent_and_underscore_wildcards() {
    let adapter = ValidationAdapter::new();
    let has_percent_match = adapter
        .validate_row("name LIKE 'a%z'", &row_with_name("abcz"))
        .expect("percent wildcard should evaluate");
    let has_underscore_match = adapter
        .validate_row("name LIKE 'a_c'", &row_with_name("abc"))
        .expect("underscore wildcard should evaluate");
    let is_underscore_two_char_match = adapter
        .validate_row("name LIKE 'a_c'", &row_with_name("abbc"))
        .expect("underscore wildcard should be exactly one character");

    assert!(has_percent_match);
    assert!(has_underscore_match);
    assert!(!is_underscore_two_char_match);
}

#[test]
fn like_wildcards_match_newlines() {
    let adapter = ValidationAdapter::new();
    for (expression, value) in [
        ("name LIKE 'a%b'", "a\nb"),
        ("name LIKE 'a_b'", "a\nb"),
        ("name SIMILAR TO 'a%b'", "a\nb"),
        ("name SIMILAR TO 'a_b'", "a\nb"),
    ] {
        assert!(
            adapter
                .validate_row(expression, &row_with_name(value))
                .expect("the pattern should treat the newline as an ordinary character"),
            "{expression}: {value:?}"
        );
    }
}

#[test]
fn null_predicate_propagates_missing_column_error() {
    let adapter = ValidationAdapter::new();
    let error = adapter
        .validate_row("missing IS NULL", &row_with_name("Alice"))
        .expect_err("missing IS NULL should not become a passing predicate");

    let message = error.to_string();
    assert!(message.contains("missing"));
}

#[test]
fn not_null_predicate_propagates_missing_column_error() {
    let adapter = ValidationAdapter::new();
    let error = adapter
        .validate_row("missing IS NOT NULL", &row_with_name("Alice"))
        .expect_err("missing IS NOT NULL should not become a failing predicate");

    let message = error.to_string();
    assert!(message.contains("missing"));
}

#[test]
fn null_predicate_preserves_valid_null_semantics() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::from([("name".to_string(), AdapterValue::Null)]);

    let is_null = adapter
        .validate_row("name IS NULL", &row)
        .expect("valid IS NULL should evaluate");
    let has_non_null_value = adapter
        .validate_row("name IS NOT NULL", &row)
        .expect("valid IS NOT NULL should evaluate");

    assert!(is_null);
    assert!(!has_non_null_value);
}

#[test]
fn predicates_use_sql_null_semantics() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::new();
    for (expression, expected) in [
        ("NULL IN (1, 2)", AdapterValue::Null),
        ("1 IN (2, NULL)", AdapterValue::Null),
        ("1 IN (1, NULL)", AdapterValue::Boolean(true)),
        ("1 NOT IN (2, NULL)", AdapterValue::Null),
        ("1 NOT IN (1, NULL)", AdapterValue::Boolean(false)),
        ("NULL BETWEEN 1 AND 2", AdapterValue::Null),
        ("1 BETWEEN NULL AND 2", AdapterValue::Null),
        ("NULL LIKE 'a%'", AdapterValue::Null),
        ("'a' LIKE NULL", AdapterValue::Null),
        ("NULL SIMILAR TO 'a%'", AdapterValue::Null),
        ("CASE NULL WHEN NULL THEN 1 ELSE 2 END", AdapterValue::Integer(2)),
    ] {
        assert_eq!(
            adapter
                .evaluate_expression(expression, &row)
                .expect("predicate should evaluate"),
            expected,
            "{expression}"
        );
    }
    assert!(!adapter
        .validate_row("NULL IN (1, 2)", &row)
        .expect("a null predicate is a violation"));
}

#[test]
fn comparisons_with_null_return_null() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::new();
    for expression in ["NULL = NULL", "NULL = 1", "NULL < 1", "1 != NULL"] {
        assert_eq!(
            adapter
                .evaluate_expression(expression, &row)
                .expect("comparison should evaluate"),
            AdapterValue::Null,
            "{expression}"
        );
        assert!(
            !adapter
                .validate_row(expression, &row)
                .expect("null comparison is a violation"),
            "{expression}"
        );
    }
}

#[test]
fn boolean_logic_uses_sql_null_semantics() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::new();
    for (expression, expected) in [
        ("NULL OR true", true),
        ("NULL AND false", false),
        ("NULL OR false", false),
        ("NULL AND true", false),
        ("true OR NULL", true),
        ("false AND NULL", false),
    ] {
        assert_eq!(
            adapter
                .validate_row(expression, &row)
                .expect("three-valued logic should evaluate"),
            expected,
            "{expression}"
        );
    }
    assert_eq!(
        adapter
            .evaluate_expression("NULL AND true", &row)
            .expect("null AND true should evaluate"),
        AdapterValue::Null
    );
    assert!(!adapter
        .validate_row("NULL", &row)
        .expect("a null predicate is a violation, not an error"));
}

#[test]
fn arithmetic_divide_by_zero_fails_closed() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::new();
    let error = adapter
        .validate_row("10 / 0 = 0", &row)
        .expect_err("divide by zero must not be substituted with zero");

    assert!(error.to_string().contains("Division by zero"));
}

#[test]
fn arithmetic_modulo_by_zero_fails_closed() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::new();
    let error = adapter
        .validate_row("10 % 0 = 0", &row)
        .expect_err("modulo by zero must not be substituted with zero");

    assert!(error.to_string().contains("Modulo by zero"));
}

#[test]
fn validation_arithmetic_fails_closed_on_integer_overflow() {
    let adapter = ValidationAdapter::new();
    let max = HashMap::from([("l".to_string(), AdapterValue::Integer(i64::MAX))]);
    let min = HashMap::from([("l".to_string(), AdapterValue::Integer(i64::MIN))]);
    for (expression, row) in [
        ("l + 1 > 0", &max),
        ("l - 1 > 0", &min),
        ("l * 2 > 0", &max),
        ("-l > 0", &min),
    ] {
        let error = adapter
            .validate_row(expression, row)
            .expect_err("integer overflow must not wrap or panic");
        assert!(
            error.to_string().contains("Integer overflow"),
            "{expression}: {error}"
        );
    }

    let in_range = HashMap::from([(
        "l".to_string(),
        AdapterValue::Integer(i64::MAX - 1),
    )]);
    assert!(
        adapter
            .validate_row("l + 1 = 9223372036854775807", &in_range)
            .expect("an in-range addition should evaluate")
    );
}

#[test]
fn validation_arithmetic_floors_integer_division_and_modulo() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::new();
    for expression in [
        "-7 / 2 = -4",
        "7 / -2 = -4",
        "-7 / -2 = 3",
        "-7 % 2 = 1",
        "7 % -2 = -1",
        "-7 % -2 = -1",
    ] {
        assert!(
            adapter
                .validate_row(expression, &row)
                .expect("valid arithmetic should evaluate"),
            "{expression}"
        );
    }
}

#[test]
fn arithmetic_valid_divide_and_modulo_still_evaluate() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::new();

    let is_divide_valid = adapter
        .validate_row("10 / 2 = 5", &row)
        .expect("valid division should evaluate");
    let is_modulo_valid = adapter
        .validate_row("10 % 3 = 1", &row)
        .expect("valid modulo should evaluate");

    assert!(is_divide_valid);
    assert!(is_modulo_valid);
}

#[test]
fn epoch_component_returns_fractional_seconds() {
    let value = super::date_component(AdapterValue::DateTime("2024-02-03 04:05:06".into()), "EPOCH")
        .expect("EPOCH is a supported component");
    assert_eq!(value, AdapterValue::Float(1_706_933_106.0));
}

#[test]
fn floor_and_ceil_accept_numeric_text_like_the_engine() {
    let adapter = ValidationAdapter::new();
    let row = row_with_name("x");
    for (expression, expected) in [
        ("FLOOR('4.7') = 4", true),
        ("CEIL('4.2') = 5", true),
        ("FLOOR('not-a-number') IS NULL", true),
    ] {
        assert_eq!(
            adapter
                .validate_row(expression, &row)
                .expect("numeric text should evaluate"),
            expected,
            "{expression}"
        );
    }
}

#[test]
fn common_value_promotion_covers_null_boolean_and_string_date() {
    use crate::adapters::AdapterValue;
    use super::PromotionScope;

    assert_eq!(
        super::promote_value_to_common_type(
            &[AdapterValue::Null, AdapterValue::Null],
            AdapterValue::Null,
            PromotionScope::AllValues,
        )
        .expect("all-null values stay null"),
        AdapterValue::Null
    );
    assert_eq!(
        super::promote_value_to_common_type(
            &[AdapterValue::Boolean(true), AdapterValue::Null],
            AdapterValue::Boolean(true),
            PromotionScope::AllValues,
        )
        .expect("boolean-only values stay boolean"),
        AdapterValue::Boolean(true)
    );
    assert_eq!(
        super::promote_value_to_common_type(
            &[
                AdapterValue::Date("2024-01-15".into()),
                AdapterValue::String("a".into()),
            ],
            AdapterValue::Date("2024-01-15".into()),
            PromotionScope::AllValues,
        )
        .expect("a string argument wins"),
        AdapterValue::String("2024-01-15".into())
    );
}

#[test]
fn common_value_promotion_covers_supported_families() {
    use crate::adapters::AdapterValue;
    use super::PromotionScope;

    let date = AdapterValue::Date("2024-01-15".into());
    let datetime = AdapterValue::DateTime("2024-01-15 10:30:00".into());
    let integer = AdapterValue::Integer(1);
    let float = AdapterValue::Float(1.5);
    let text = AdapterValue::String("a".into());

    assert_eq!(
        super::promote_value_to_common_type(
            &[integer.clone(), text.clone()],
            integer.clone(),
            PromotionScope::AllValues,
        )
        .expect("string family promotes"),
        AdapterValue::String("1".into())
    );
    assert_eq!(
        super::promote_value_to_common_type(&[integer.clone(), float.clone()], integer.clone(), PromotionScope::AllValues)
            .expect("numeric family promotes"),
        AdapterValue::Float(1.0)
    );
    assert_eq!(
        super::promote_value_to_common_type(&[date.clone(), datetime.clone()], date.clone(), PromotionScope::AllValues)
            .expect("temporal family promotes"),
        AdapterValue::DateTime("2024-01-15 00:00:00.000000".into())
    );
    assert_eq!(
        super::promote_value_to_common_type(&[date.clone(), integer.clone()], date.clone(), PromotionScope::AllValues)
            .expect("temporal-plus-numeric promotes"),
        AdapterValue::Integer(19_737)
    );
    assert_eq!(
        super::promote_value_to_common_type(
            &[AdapterValue::List(vec![integer.clone()])],
            AdapterValue::List(vec![integer]),
            PromotionScope::AllValues,
        )
        .expect("list-only remains a list"),
        AdapterValue::List(vec![AdapterValue::Integer(1)])
    );
    assert!(
        super::promote_value_to_common_type(
            &[date, AdapterValue::Boolean(true)],
            AdapterValue::Boolean(true),
            PromotionScope::AllValues,
        )
        .is_err(),
        "unsupported families fail closed"
    );
}

#[test]
fn decimal_literal_arithmetic_is_exact_in_validation() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::from([("d".to_string(), AdapterValue::Float(0.07))]);
    // In f64, 0.06 + 0.01 is 0.06999999999999999 and would reject 0.07.
    let kept = adapter
        .validate_row("d BETWEEN 0.06 - 0.01 AND 0.06 + 0.01", &row)
        .expect("decimal literal bounds should evaluate");
    assert!(kept);
    assert!(adapter.validate_row("0.1 + 0.2 = 0.3", &row).expect("folded sum should compare"));
}

#[test]
fn extended_operators_match_the_sql_engine() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::from([
        ("a".to_string(), AdapterValue::Integer(-7)),
        ("b".to_string(), AdapterValue::Null),
        ("s".to_string(), AdapterValue::String("Ab".to_string())),
    ]);
    let holds = |rule: &str| adapter.validate_row(rule, &row).unwrap_or_else(|error| panic!("{rule}: {error}"));
    assert!(holds("a // 2 = -4"));
    assert!(holds("a >> 1 = -4"));
    assert!(holds("a << 2 = -28"));
    assert!(holds("(a & 3) = 1 AND (a | 8) = -7"));
    assert!(holds("b <=> NULL"));
    assert!(!holds("a <=> NULL"));
    assert!(holds("s REGEXP '^[A-Z]'"));
    assert!(holds("s NOT REGEXP 'x'"));
    assert!(holds("(a, 1) < (-7, 2)"));
    // `(-7, NULL) = (-7, 0)` is unknown, which a rule treats as not holding.
    assert!(!holds("(a, b) = (-7, 0)"));
    assert!(adapter.validate_row("a // 0 = 1", &row).is_err());
}

#[test]
fn div_keyword_and_between_symmetric_in_validation() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::from([("a".to_string(), AdapterValue::Integer(-7))]);
    let holds = |rule: &str| adapter.validate_row(rule, &row).unwrap_or_else(|error| panic!("{rule}: {error}"));
    assert!(holds("a DIV 2 = -4"));
    assert!(holds("~a = 6"));
    assert!(holds("a BETWEEN SYMMETRIC 0 AND -10"));
    assert!(!holds("a BETWEEN 0 AND -10"));
}

#[test]
fn rewrite_functions_in_validation() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::from([("a".to_string(), AdapterValue::Integer(-7)), ("b".to_string(), AdapterValue::Null)]);
    let holds = |rule: &str| adapter.validate_row(rule, &row).unwrap_or_else(|error| panic!("{rule}: {error}"));
    assert!(holds("DIV(a, 2) = -4"));
    assert!(holds("DECODE(b, NULL, 'none', 'some') = 'none'"));
    assert!(holds("CHOOSE(2, 'x', 'y') = 'y'"));
}

#[test]
fn negative_round_precision_in_validation() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::from([("n".to_string(), AdapterValue::Integer(-25)), ("x".to_string(), AdapterValue::Float(1234.5))]);
    let holds = |rule: &str| adapter.validate_row(rule, &row).unwrap_or_else(|error| panic!("{rule}: {error}"));
    assert!(holds("ROUND(n, -1) = -30"));
    assert!(holds("ROUND(x, -2) = 1200"));
    assert!(holds("TRUNC(x, -1) = 1230"));
}
