#[hegel::test]
fn arithmetic_expressions_parse(tc: hegel::TestCase) {
    let col = tc.draw(safe_column_gen());
    let op = tc.draw(sampled_from(vec!["+", "-", "*"]));
    let val = tc.draw(integers::<i64>().min_value(1).max_value(1000));

    let sql = format!("{col} {op} {val}");
    let parsed = seaglass_sql::parse_sql(&sql);
    assert!(
        parsed.is_ok(),
        "should parse arithmetic: {sql:?}, error: {:?}",
        parsed.err()
    );
}

#[hegel::test]
fn cast_expressions_parse(tc: hegel::TestCase) {
    let col = tc.draw(safe_column_gen());
    let target_type = tc.draw(sampled_from(vec![
        "INTEGER", "BIGINT", "FLOAT", "DOUBLE", "VARCHAR", "BOOLEAN", "DATE",
    ]));

    let sql = format!("CAST({col} AS {target_type})");
    assert_parses_and_translates(SqlTranslationCase {
        sql: &sql,
        context: "cast expression",
    });
}

#[hegel::test]
fn nested_parentheses_parse(tc: hegel::TestCase) {
    let col = tc.draw(safe_column_gen());
    let val = tc.draw(numeric_literal_gen());
    let depth = tc.draw(integers::<u32>().min_value(1).max_value(5));

    let mut sql = format!("{col} = {val}");
    for _ in 0..depth {
        sql = format!("({sql})");
    }

    let parsed = seaglass_sql::parse_sql(&sql);
    assert!(
        parsed.is_ok(),
        "should parse nested parens (depth {depth}): {sql:?}, error: {:?}",
        parsed.err()
    );
}

#[hegel::test]
fn case_expression_parses(tc: hegel::TestCase) {
    let col = tc.draw(safe_column_gen());
    let n_whens = tc.draw(integers::<u32>().min_value(1).max_value(4));

    let mut whens = String::new();
    for i in 0..n_whens {
        whens.push_str(&format!(" WHEN {col} = {i} THEN '{col}_{i}'"));
    }

    let sql = format!("CASE{whens} ELSE 'other' END");
    assert_parses_and_translates(SqlTranslationCase {
        sql: &sql,
        context: "case expression",
    });
}

// ── Reserved-word identifiers ───────────────────────────────────────

fn reserved_word_gen() -> impl hegel::Generator<String> {
    sampled_from(vec![
        "SELECT".to_string(),
        "FROM".to_string(),
        "WHERE".to_string(),
        "ORDER".to_string(),
        "GROUP".to_string(),
        "INSERT".to_string(),
        "UPDATE".to_string(),
        "DELETE".to_string(),
        "TABLE".to_string(),
        "INDEX".to_string(),
        "CREATE".to_string(),
        "DROP".to_string(),
        "ALTER".to_string(),
        "JOIN".to_string(),
        "HAVING".to_string(),
        "BETWEEN".to_string(),
        "LIKE".to_string(),
        "IN".to_string(),
        "AS".to_string(),
        "ON".to_string(),
        "NULL".to_string(),
        "NOT".to_string(),
        "AND".to_string(),
        "OR".to_string(),
        "IS".to_string(),
        "CASE".to_string(),
        "WHEN".to_string(),
        "THEN".to_string(),
        "ELSE".to_string(),
        "END".to_string(),
        "LIMIT".to_string(),
        "OFFSET".to_string(),
        "UNION".to_string(),
        "ALL".to_string(),
        "EXISTS".to_string(),
        "ANY".to_string(),
        "SOME".to_string(),
    ])
}

/// SQL reserved words used as double-quoted column names parse and translate.
#[hegel::test]
fn reserved_word_as_quoted_column_parses(tc: hegel::TestCase) {
    let word = tc.draw(reserved_word_gen());
    let val = tc.draw(numeric_literal_gen());
    let op = tc.draw(comparison_op_gen());

    let sql = format!("\"{word}\" {op} {val}");
    assert_parses_and_translates(SqlTranslationCase {
        sql: &sql,
        context: "reserved word as quoted column",
    });
}

/// Comparison between two reserved-word-named columns parses.
#[hegel::test]
fn two_reserved_word_columns_parse(tc: hegel::TestCase) {
    let word_a = tc.draw(reserved_word_gen());
    let word_b = tc.draw(reserved_word_gen());
    let op = tc.draw(comparison_op_gen());

    let sql = format!("\"{word_a}\" {op} \"{word_b}\"");
    let parsed = seaglass_sql::parse_sql(&sql);
    assert!(
        parsed.is_ok(),
        "two reserved-word columns should parse: {sql:?}, error: {:?}",
        parsed.err()
    );
}
