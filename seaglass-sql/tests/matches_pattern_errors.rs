//! Malformed and unsupported patterns fail before execution.

#[test]
fn malformed_and_dynamic_patterns_keep_distinct_error_categories() {
    for operator in ["MATCHES", "SIMILAR TO"] {
        let malformed = seaglass_sql::parse_sql(&format!("name {operator} '['"))
            .expect("malformed regex still parses as a SQL expression");
        let error = seaglass_sql::to_polars(&malformed).expect_err("malformed regex must fail");
        assert!(matches!(error, seaglass_sql::ExpressionError::SyntaxError(_)), "{error}");

        let dynamic = seaglass_sql::parse_sql(&format!("name {operator} other"))
            .expect("column pattern parses as a SQL expression");
        let error = seaglass_sql::to_polars(&dynamic).expect_err("dynamic pattern must be refused");
        assert!(matches!(error, seaglass_sql::ExpressionError::UnsupportedOperation(_)), "{error}");
    }
}
