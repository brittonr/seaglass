    #[test]
    fn upper_string() {
        let s = sample_schema();
        assert_eq!(check_expr("UPPER(name)", &s).unwrap(), ExprType::String);
    }

    #[test]
    fn upper_integer_error() {
        let s = sample_schema();
        let err = check_expr("UPPER(age)", &s).unwrap_err();
        assert!(err.message.contains("UPPER"), "error: {err}");
        assert!(err.message.contains("String"), "error: {err}");
    }

    #[test]
    fn length_string() {
        let s = sample_schema();
        assert_eq!(check_expr("LENGTH(name)", &s).unwrap(), ExprType::Integer);
    }

    #[test]
    fn concat_strings() {
        let s = sample_schema();
        assert_eq!(
            check_expr("CONCAT(first_name, ' ', last_name)", &s).unwrap(),
            ExprType::String
        );
    }

    // ── Math functions ───────────────────────────────────────────────────

    #[test]
    fn abs_numeric() {
        let s = sample_schema();
        assert_eq!(check_expr("ABS(price)", &s).unwrap(), ExprType::Float);
    }

    #[test]
    fn abs_string_error() {
        let s = sample_schema();
        let err = check_expr("ABS(name)", &s).unwrap_err();
        assert!(err.message.contains("ABS"), "error: {err}");
    }

    #[test]
    fn round_returns_float() {
        let s = sample_schema();
        assert_eq!(check_expr("ROUND(price, 2)", &s).unwrap(), ExprType::Float);
    }

    // ── CASE ─────────────────────────────────────────────────────────────

    #[test]
    fn case_matching_branches() {
        let s = sample_schema();
        assert_eq!(
            check_expr("CASE WHEN age < 18 THEN 'minor' ELSE 'adult' END", &s).unwrap(),
            ExprType::String
        );
    }

    #[test]
    fn case_mismatched_branches() {
        let s = sample_schema();
        let err = check_expr("CASE WHEN age < 18 THEN 'minor' ELSE 42 END", &s).unwrap_err();
        assert!(err.message.contains("Incompatible"), "error: {err}");
    }

    // ── COALESCE ─────────────────────────────────────────────────────────

    #[test]
    fn coalesce_compatible() {
        let s = sample_schema();
        assert_eq!(
            check_expr("COALESCE(first_name, last_name)", &s).unwrap(),
            ExprType::String
        );
    }

    #[test]
    fn coalesce_incompatible() {
        let s = sample_schema();
        let err = check_expr("COALESCE(name, age)", &s).unwrap_err();
        assert!(err.message.contains("Incompatible"), "error: {err}");
    }

    // ── IS NULL ──────────────────────────────────────────────────────────

    #[test]
    fn is_null_any_type() {
        let s = sample_schema();
        assert_eq!(check_expr("name IS NULL", &s).unwrap(), ExprType::Boolean);
        assert_eq!(
            check_expr("price IS NOT NULL", &s).unwrap(),
            ExprType::Boolean
        );
    }

    // ── Unknown tolerance ────────────────────────────────────────────────

    #[test]
    fn unknown_column_no_error() {
        let s = sample_schema();
        // nonexistent column → Unknown, arithmetic with Unknown → Unknown
        assert_eq!(
            check_expr("nonexistent * 2", &s).unwrap(),
            ExprType::Unknown
        );
    }

    #[test]
    fn unknown_function_no_error() {
        let s = sample_schema();
        assert_eq!(
            check_expr("CUSTOM_FUNC(name)", &s).unwrap(),
            ExprType::Unknown
        );
    }

    // ── Error messages ───────────────────────────────────────────────────

    #[test]
    fn error_includes_column_name() {
        let s = sample_schema();
        let err = check_expr("name * 2", &s).unwrap_err();
        assert!(err.message.contains("name"), "should mention column name");
    }

    #[test]
    fn error_includes_suggestion() {
        let s = sample_schema();
        let err = check_expr("name + 10", &s).unwrap_err();
        let suggestion = match err.suggestion.as_deref() {
            Some(value) => value,
            None => {
                assert!(false, "should suggest a conversion");
                std::process::abort();
            }
        };
        if suggestion.contains("TO_INT") {
            return;
        }
        assert!(
            suggestion.contains("TO_FLOAT"),
            "suggestion: {suggestion:?}"
        );
    }

    // ── schema_from_polars ───────────────────────────────────────────────

    #[test]
    fn polars_schema_conversion() {
        use polars::prelude::*;
        let df = df! {
            "a" => &[1i64],
            "b" => &[1.0f64],
            "c" => &["x"],
        }
        .unwrap();
        let schema = schema_from_polars(df.schema().as_ref());
        assert_eq!(schema.get("a"), Some(&ExprType::Integer));
        assert_eq!(schema.get("b"), Some(&ExprType::Float));
        assert_eq!(schema.get("c"), Some(&ExprType::String));
    }

    #[test]
    fn polars_wide_integer_types_remain_integer_facts() {
        assert_eq!(
            polars_dtype_to_expr_type(&polars::prelude::DataType::Int128),
            ExprType::Integer
        );
        assert_eq!(
            polars_dtype_to_expr_type(&polars::prelude::DataType::UInt128),
            ExprType::Integer
        );
    }
