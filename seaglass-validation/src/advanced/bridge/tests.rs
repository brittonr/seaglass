#[cfg(test)]
mod tests {
    use super::*;

    fn parse(expression: &str) -> seaglass_sql::engine::ParsedExpr {
        seaglass_sql::parse_sql(expression).expect("test expression should parse")
    }

    #[test]
    fn try_lowering_preserves_supported_expression() {
        let parsed = parse("age >= 18 AND name LIKE 'A%'");
        let lowered = try_from_parsed_expr(&parsed).expect("supported expression should lower");

        assert!(matches!(
            lowered,
            crate::advanced::ValidationExpression::BinaryOp { .. }
        ));
    }

    #[test]
    fn try_lowering_rejects_cast_instead_of_dropping_target() {
        let parsed = parse("CAST(age AS TEXT) = '18'");
        let error = try_from_parsed_expr(&parsed)
            .expect_err("CAST target must not be silently dropped during lowering");

        assert!(
            error
                .to_string()
                .contains("Unsupported validation expression lowering")
        );
        assert!(error.to_string().contains("CAST"));
    }

    #[test]
    fn try_lowering_rejects_unknown_binary_operator() {
        let parsed = parse("flags & 1 = 1");
        let error = try_from_parsed_expr(&parsed)
            .expect_err("unsupported binary operator must not become UNKNOWN");

        assert!(
            error
                .to_string()
                .contains("Unsupported validation expression lowering")
        );
        assert!(error.to_string().contains("binary operator"));
    }
}
