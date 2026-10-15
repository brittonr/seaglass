use hegel::generators::*;

#[derive(Clone, Copy)]
struct SqlTranslationCase<'a> {
    sql: &'a str,
    context: &'a str,
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn parsed_expression(case: SqlTranslationCase<'_>) -> seaglass_sql::ParsedExpr {
    let parsed = seaglass_sql::parse_sql(case.sql);
    assert!(
        parsed.is_ok(),
        "{}: should parse {:?}, error: {:?}",
        case.context,
        case.sql,
        parsed.err()
    );
    must_ok(parsed, case.context)
}

fn assert_parses_and_translates(case: SqlTranslationCase<'_>) {
    let parsed = parsed_expression(case);
    let polars = seaglass_sql::to_polars(&parsed);
    assert!(
        polars.is_ok(),
        "{}: should translate {:?}, error: {:?}",
        case.context,
        case.sql,
        polars.err()
    );
}

// ── Generators ──────────────────────────────────────────────────────

fn numeric_literal_gen() -> impl hegel::Generator<String> {
    integers::<i64>()
        .min_value(-1_000_000)
        .max_value(1_000_000)
        .map(|n| n.to_string())
}

fn comparison_op_gen() -> impl hegel::Generator<String> {
    sampled_from(vec![
        "=".to_string(),
        "!=".to_string(),
        "<".to_string(),
        ">".to_string(),
        "<=".to_string(),
        ">=".to_string(),
    ])
}

fn logical_op_gen() -> impl hegel::Generator<String> {
    sampled_from(vec!["AND".to_string(), "OR".to_string()])
}

fn safe_column_gen() -> impl hegel::Generator<String> {
    // Column names that won't collide with SQL keywords
    sampled_from(vec![
        "col_a".to_string(),
        "col_b".to_string(),
        "val".to_string(),
        "amount".to_string(),
        "score".to_string(),
        "qty".to_string(),
        "price".to_string(),
    ])
}

// ── Property Tests ──────────────────────────────────────────────────

#[hegel::test]
fn numeric_comparisons_parse_without_error(tc: hegel::TestCase) {
    let col = tc.draw(safe_column_gen());
    let op = tc.draw(comparison_op_gen());
    let val = tc.draw(numeric_literal_gen());

    let sql = format!("{col} {op} {val}");
    assert_parses_and_translates(SqlTranslationCase {
        sql: &sql,
        context: "numeric comparison",
    });
}

#[hegel::test]
fn string_comparisons_parse_without_error(tc: hegel::TestCase) {
    let col = tc.draw(safe_column_gen());
    let val = tc.draw(text().min_size(0).max_size(20));
    // Avoid quotes in value (they'd break the SQL literal)
    tc.assume(!val.contains('\'') && !val.contains('\\'));

    let sql = format!("{col} = '{val}'");
    assert_parses_and_translates(SqlTranslationCase {
        sql: &sql,
        context: "string comparison",
    });
}

#[hegel::test]
fn compound_conditions_parse(tc: hegel::TestCase) {
    let col1 = tc.draw(safe_column_gen());
    let col2 = tc.draw(safe_column_gen());
    let op1 = tc.draw(comparison_op_gen());
    let op2 = tc.draw(comparison_op_gen());
    let logic = tc.draw(logical_op_gen());
    let v1 = tc.draw(numeric_literal_gen());
    let v2 = tc.draw(numeric_literal_gen());

    let sql = format!("{col1} {op1} {v1} {logic} {col2} {op2} {v2}");
    assert_parses_and_translates(SqlTranslationCase {
        sql: &sql,
        context: "compound condition",
    });
}

#[hegel::test]
fn is_null_parses(tc: hegel::TestCase) {
    let col = tc.draw(safe_column_gen());
    let is_negated = tc.draw(booleans());

    let sql = if is_negated {
        format!("{col} IS NOT NULL")
    } else {
        format!("{col} IS NULL")
    };

    assert_parses_and_translates(SqlTranslationCase {
        sql: &sql,
        context: "null check",
    });
}

#[hegel::test]
fn between_parses(tc: hegel::TestCase) {
    let col = tc.draw(safe_column_gen());
    let low = tc.draw(integers::<i64>().min_value(-1000).max_value(0));
    let high = tc.draw(integers::<i64>().min_value(1).max_value(1000));

    let sql = format!("{col} BETWEEN {low} AND {high}");
    assert_parses_and_translates(SqlTranslationCase {
        sql: &sql,
        context: "between expression",
    });
}

#[hegel::test]
fn in_list_parses(tc: hegel::TestCase) {
    let col = tc.draw(safe_column_gen());
    let vals: Vec<i64> = tc.draw(
        vecs(integers::<i64>().min_value(-100).max_value(100))
            .min_size(1)
            .max_size(10),
    );
    let val_str = vals
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(", ");

    let sql = format!("{col} IN ({val_str})");
    assert_parses_and_translates(SqlTranslationCase {
        sql: &sql,
        context: "in-list expression",
    });
}
