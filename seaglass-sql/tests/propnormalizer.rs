#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;

const MATCHES_TO_SIMILAR_TO_GROWTH_BYTES: usize = 3;
const NORMALIZER_GROWTH_SLACK_BYTES: usize = 10;

// ── Generators ──────────────────────────────────────────────────────

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn sql_fragment_gen() -> impl hegel::Generator<String> {
    // SQL-like fragments that exercise normalizer paths
    sampled_from(vec![
        "x == 1".to_string(),
        "name MATCHES 'foo'".to_string(),
        "x IN [1, 2, 3]".to_string(),
        "`col name`".to_string(),
        "x = 1 AND y = 2".to_string(),
        "'hello world'".to_string(),
        "col1 == 'test'".to_string(),
        "status IN ['active', 'pending']".to_string(),
        "`my col` == 'val'".to_string(),
        "x MATCHES 'abc' AND y IN [1]".to_string(),
    ])
}

fn identifier_gen() -> impl hegel::Generator<String> {
    // Column-name-like identifiers
    text().min_size(1).max_size(20)
}

// ── Property Tests ──────────────────────────────────────────────────

#[hegel::test]
fn idempotent(tc: hegel::TestCase) {
    let input = tc.draw(sql_fragment_gen());
    let once = seaglass_sql::engine::normalizer::normalize(&input);
    let twice = seaglass_sql::engine::normalizer::normalize(&once);
    assert_eq!(
        once, twice,
        "normalize should be idempotent.\n  input:  {input:?}\n  once:   {once:?}\n  twice:  {twice:?}"
    );
}

#[hegel::test]
fn double_equals_removed(tc: hegel::TestCase) {
    let col = tc.draw(identifier_gen());
    tc.assume(!col.contains('\'') && !col.contains('`') && !col.contains('"'));
    let input = format!("{col} == 42");
    let result = seaglass_sql::engine::normalizer::normalize(&input);

    // Count single '=' that aren't part of '==' or other operators
    assert!(
        !result.contains("=="),
        "normalized output should not contain '==': {result:?}"
    );
}

#[hegel::test]
fn string_literals_preserved(tc: hegel::TestCase) {
    let content = tc.draw(text().min_size(0).max_size(30));
    // Avoid single quotes inside the string (they'd need escaping)
    tc.assume(!content.contains('\''));

    let input = format!("'{content}'");
    let result = seaglass_sql::engine::normalizer::normalize(&input);

    assert!(
        result.contains(&format!("'{content}'")),
        "string literal should pass through unchanged.\n  input:  {input:?}\n  result: {result:?}"
    );
}

#[hegel::test]
fn double_equals_inside_strings_preserved(_tc: hegel::TestCase) {
    let input = "'x == y'";
    let result = seaglass_sql::engine::normalizer::normalize(input);
    assert_eq!(
        result, "'x == y'",
        "== inside string literal should be preserved"
    );
}

#[hegel::test]
fn matches_becomes_similar_to(tc: hegel::TestCase) {
    let col = tc.draw(identifier_gen());
    tc.assume(!col.contains('\'') && !col.is_empty());
    // Filter out identifiers that contain MATCHES as a substring
    tc.assume(!col.to_uppercase().contains("MATCHES"));
    // An opening backtick or double quote swallows the rest of the statement
    // into the quoted identifier, so the keyword is legitimately untouched
    tc.assume(!col.contains('`'));
    tc.assume(!col.contains('"'));
    let pattern = tc.draw(text().min_size(1).max_size(20));
    tc.assume(!pattern.contains('\''));

    let input = format!("{col} MATCHES '{pattern}'");
    let result = seaglass_sql::engine::normalizer::normalize(&input);

    assert!(
        result.contains("SIMILAR TO"),
        "MATCHES should become SIMILAR TO.\n  input:  {input:?}\n  result: {result:?}"
    );
    assert!(
        !result.contains("MATCHES"),
        "MATCHES should be replaced.\n  result: {result:?}"
    );
}

#[hegel::test]
fn in_brackets_become_parens(tc: hegel::TestCase) {
    let col = tc.draw(identifier_gen());
    tc.assume(!col.contains('[') && !col.contains(']') && !col.contains('\''));
    // Filter out identifiers ending with IN
    tc.assume(!col.to_uppercase().ends_with("IN"));
    // Backticks and double quotes swallow everything until the closing quote
    tc.assume(!col.contains('`'));
    tc.assume(!col.contains('"'));

    let vals: Vec<i32> = tc.draw(vecs(integers::<i32>()).min_size(1).max_size(5));
    let val_str = vals
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(", ");

    let input = format!("{col} IN [{val_str}]");
    let result = seaglass_sql::engine::normalizer::normalize(&input);

    assert!(
        !result.contains('['),
        "[ should be replaced by (.\n  input:  {input:?}\n  result: {result:?}"
    );
    assert!(
        !result.contains(']'),
        "] should be replaced by ).\n  input:  {input:?}\n  result: {result:?}"
    );
    assert!(
        result.contains('('),
        "result should contain (.\n  result: {result:?}"
    );
}

#[hegel::test]
fn backticks_become_double_quotes(tc: hegel::TestCase) {
    let col = tc.draw(identifier_gen());
    tc.assume(!col.contains('`') && !col.contains('"') && !col.is_empty());

    let input = format!("`{col}`");
    let result = seaglass_sql::engine::normalizer::normalize(&input);

    assert_eq!(
        result,
        format!("\"{col}\""),
        "backtick identifier should become double-quoted"
    );
}

#[hegel::test]
fn output_length_reasonable(tc: hegel::TestCase) {
    let input = tc.draw(sql_fragment_gen());
    let result = seaglass_sql::engine::normalizer::normalize(&input);

    // SIMILAR TO is longer than MATCHES (10 vs 7), and parens same as brackets.
    // So output can be slightly longer but not unbounded.
    let matches_growth_bytes = input
        .matches("MATCHES")
        .count()
        .saturating_mul(MATCHES_TO_SIMILAR_TO_GROWTH_BYTES);
    let max_growth_bytes = input
        .len()
        .saturating_add(matches_growth_bytes)
        .saturating_add(NORMALIZER_GROWTH_SLACK_BYTES);
    assert!(
        result.len() <= max_growth_bytes,
        "output grew too much: input len {}, output len {}, max {}",
        input.len(),
        result.len(),
        max_growth_bytes
    );
}

#[hegel::test]
fn empty_input_returns_empty(_tc: hegel::TestCase) {
    let result = seaglass_sql::engine::normalizer::normalize("");
    assert_eq!(result, "", "empty input should produce empty output");
}

#[hegel::test]
fn plain_sql_unchanged(tc: hegel::TestCase) {
    // Standard SQL without any Seaglass extensions should pass through
    let inputs = vec![
        "x = 1",
        "x > 5 AND y < 10",
        "name = 'hello'",
        "col IN (1, 2, 3)",
        "x IS NULL",
        "x BETWEEN 1 AND 10",
    ];
    let input = tc.draw(sampled_from(inputs));
    let result = seaglass_sql::engine::normalizer::normalize(input);
    assert_eq!(result, input, "standard SQL should pass through unchanged");
}

#[hegel::test]
fn matches_case_insensitive(tc: hegel::TestCase) {
    let variants = vec!["MATCHES", "matches", "Matches", "mAtChEs"];
    let variant = tc.draw(sampled_from(variants));

    let input = format!("col {variant} 'pattern'");
    let result = seaglass_sql::engine::normalizer::normalize(&input);

    assert!(
        result.contains("SIMILAR TO"),
        "{variant} should normalize to SIMILAR TO.\n  result: {result:?}"
    );
}
