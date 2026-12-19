//! Lowering policy tests.

use super::*;

#[test]
fn unknown_predicates_lower_to_null_functions() {
    for (expression, expected) in [
        ("value IS UNKNOWN", "is_null"),
        ("value IS NOT UNKNOWN", "is_not_null"),
    ] {
        let parsed = parse(expression);
        let lowered = try_to_validation_expr(&parsed).expect("unknown predicate should lower");
        match lowered {
            crate::definitions::ValidationExpression::Function { name, .. } => {
                assert_eq!(name, expected, "{expression}");
            }
            other => panic!("{expression} lowered to {other:?}"),
        }
    }
}

fn parse(expression: &str) -> sqlparser::ast::Expr {
    let dialect = sqlparser::dialect::GenericDialect {};
    let parser = sqlparser::parser::Parser::new(&dialect).try_with_sql(expression);
    let Ok(mut parser) = parser else {
        panic!("test expression parser must initialize");
    };
    let parsed = parser.parse_expr();
    let Ok(parsed) = parsed else {
        panic!("test expression must parse");
    };
    parsed
}

#[test]
fn try_lowering_preserves_supported_expression() {
    let parsed = parse("age >= 18 AND name LIKE 'A%'");
    let lowered = try_to_validation_expr(&parsed).expect("supported expression should lower");

    assert!(matches!(
        lowered,
        crate::definitions::ValidationExpression::BinaryOp { .. }
    ));
}

#[test]
fn try_lowering_rejects_cast_instead_of_dropping_target() {
    let parsed = parse("CAST(age AS TEXT) = '18'");
    let error = try_to_validation_expr(&parsed)
        .expect_err("CAST target must not be silently dropped during lowering");

    assert!(error
        .to_string()
        .contains("Unsupported validation expression lowering"));
    assert!(error.to_string().contains("CAST"));
}

#[test]
fn try_lowering_rejects_unknown_binary_operator() {
    let parsed = parse("flags & 1 = 1");
    let error = try_to_validation_expr(&parsed)
        .expect_err("unsupported binary operator must not become UNKNOWN");

    assert!(error
        .to_string()
        .contains("Unsupported validation expression lowering"));
    assert!(error.to_string().contains("binary operator"));
}
