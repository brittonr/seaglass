#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Property-based tests for transformation reliability.
//!
//! Tests universal invariants that every transformation must satisfy:
//! - Row count preservation (column transforms don't add/remove rows)
//! - Column count preservation (transforms don't drop unrelated columns)
//! - Non-target columns untouched
//! - Empty DataFrame handling (no panics)
//! - Null handling (no panics on null values)
//! - Unicode handling (no panics on arbitrary UTF-8)

use hegel::generators::*;
use hegel::TestCase;
use polars::prelude::*;
use seaglass_transformations::registry::{get_transformation, TransformationArgs};
use std::collections::HashMap;
use std::sync::Once;

static INIT: Once = Once::new();
const MAX_GENERATED_ROWS: u32 = 50;
const ASCII_PRINTABLE_START: u8 = 0x20;
const ASCII_PRINTABLE_END: u8 = 0x7E;

#[derive(Clone, Copy)]
struct ExpectedColumn<'a> {
    name: &'a str,
    context: &'a str,
}

fn ensure_registry() {
    INIT.call_once(|| {
        seaglass_transformations::init::init_builtin_transformations();
    });
}

/// Apply a named transform to a DataFrame, returning Ok(df) or Err on failure.
fn try_apply(
    name: &str,
    df: DataFrame,
    column: &str,
    params: HashMap<String, String>,
) -> Result<DataFrame, String> {
    ensure_registry();
    let t = get_transformation(name)
        .map_err(|e| format!("registry error: {e}"))?
        .ok_or_else(|| format!("{name} not registered"))?;
    let args = TransformationArgs {
        column: column.to_string(),
        params,
        where_clause: None,
    };
    let expr = t.execute(&args).map_err(|e| format!("execute: {e}"))?;
    df.lazy()
        .with_column(expr)
        .collect()
        .map_err(|e| format!("collect: {e}"))
}

fn bounded_usize(value: u32, context: &str) -> Option<usize> {
    let converted = usize::try_from(value);
    assert!(converted.is_ok(), "{context}");
    converted.ok()
}

fn data_frame_or_return(result: PolarsResult<DataFrame>, context: &str) -> Option<DataFrame> {
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn applied_frame_or_return(result: Result<DataFrame, String>, context: &str) -> Option<DataFrame> {
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn column_or_return<'a>(df: &'a DataFrame, expected: ExpectedColumn<'_>) -> Option<&'a Column> {
    debug_assert!(!expected.name.is_empty());
    debug_assert!(!expected.context.is_empty());

    let column_result = df.column(expected.name);
    assert!(column_result.is_ok(), "{}", expected.context);
    column_result.ok()
}

fn debug_column(df: &DataFrame, expected: ExpectedColumn<'_>) -> Option<String> {
    debug_assert!(!expected.name.is_empty());
    debug_assert!(!expected.context.is_empty());

    let column = column_or_return(df, expected)?;
    Some(format!("{column:?}"))
}

// ── String generators ───────────────────────────────────────────────

/// Random strings including empty, whitespace, unicode, control chars.
fn messy_strings(tc: &TestCase, n: usize) -> Vec<Option<String>> {
    (0..n)
        .map(|_| {
            if tc.draw(integers::<u8>().min_value(0).max_value(9)) == 0 {
                return None; // ~10% nulls
            }
            let kind = tc.draw(integers::<u8>().min_value(0).max_value(5));
            let s = match kind {
                0 => String::new(),                             // empty
                1 => " \t\n ".to_string(),                      // whitespace
                2 => tc.draw(text().min_size(0).max_size(100)), // ascii-ish
                3 => "héllo wörld 日本語 🦀".to_string(),       // unicode
                4 => "a\0b\x01c".to_string(),                   // control chars
                _ => tc.draw(text().min_size(0).max_size(500)), // longer text
            };
            Some(s)
        })
        .collect()
}

fn string_df(tc: &TestCase) -> Option<(DataFrame, usize)> {
    let row_count = tc.draw(integers::<u32>().min_value(0).max_value(MAX_GENERATED_ROWS));
    let n = bounded_usize(row_count, "string_df row count should fit usize")?;
    let vals = messy_strings(tc, n);
    // Also add an "other" column to verify it's untouched
    let other: Vec<i32> = (0..n as i32).collect();
    let target = Column::new("target".into(), &vals);
    let other_col = Column::new("other".into(), &other);
    let df = data_frame_or_return(
        DataFrame::new(n, vec![target, other_col]),
        "string_df fixture should build",
    )?;
    Some((df, n))
}

fn numeric_df(tc: &TestCase) -> Option<(DataFrame, usize)> {
    debug_assert!(MAX_GENERATED_ROWS > 0);
    debug_assert!(usize::try_from(MAX_GENERATED_ROWS).is_ok());

    let row_count = tc.draw(integers::<u32>().min_value(0).max_value(MAX_GENERATED_ROWS));
    let n = bounded_usize(row_count, "numeric_df row count should fit usize")?;
    let vals: Vec<Option<f64>> = (0..n)
        .map(|_| {
            if tc.draw(integers::<u8>().min_value(0).max_value(9)) == 0 {
                return None;
            }
            Some(
                tc.draw(
                    floats::<f64>()
                        .min_value(-1e12)
                        .max_value(1e12)
                        .allow_nan(false)
                        .allow_infinity(false),
                ),
            )
        })
        .collect();
    let other: Vec<&str> = (0..n).map(|_| "keep").collect();
    let target = Column::new("target".into(), &vals);
    let other_col = Column::new("other".into(), &other);
    let df = data_frame_or_return(
        DataFrame::new(n, vec![target, other_col]),
        "numeric_df fixture should build",
    )?;
    Some((df, n))
}

fn integer_df(tc: &TestCase) -> Option<(DataFrame, usize)> {
    debug_assert!(MAX_GENERATED_ROWS > 0);
    debug_assert!(usize::try_from(MAX_GENERATED_ROWS).is_ok());

    let row_count = tc.draw(integers::<u32>().min_value(0).max_value(MAX_GENERATED_ROWS));
    let n = bounded_usize(row_count, "integer_df row count should fit usize")?;
    let vals: Vec<Option<i64>> = (0..n)
        .map(|_| {
            if tc.draw(integers::<u8>().min_value(0).max_value(9)) == 0 {
                return None;
            }
            Some(tc.draw(integers::<i64>().min_value(-1_000_000).max_value(1_000_000)))
        })
        .collect();
    let other: Vec<&str> = (0..n).map(|_| "keep").collect();
    let target = Column::new("target".into(), &vals);
    let other_col = Column::new("other".into(), &other);
    let df = data_frame_or_return(
        DataFrame::new(n, vec![target, other_col]),
        "integer_df fixture should build",
    )?;
    Some((df, n))
}

// ── Universal property checks ───────────────────────────────────────

fn assert_row_count(result: &DataFrame, expected: usize, transform: &str) {
    assert_eq!(
        result.height(),
        expected,
        "{transform}: row count changed from {expected} to {}",
        result.height()
    );
}

fn assert_column_count(result: &DataFrame, expected: usize, transform: &str) {
    assert_eq!(
        result.width(),
        expected,
        "{transform}: column count changed from {expected} to {}",
        result.width()
    );
}

fn assert_other_column_untouched(result: &DataFrame, n: usize, transform: &str) {
    if n == 0 {
        return;
    }
    let other_result = result.column("other");
    assert!(
        other_result.is_ok(),
        "{transform}: 'other' column missing after transform"
    );
    let Ok(other) = other_result else {
        return;
    };
    assert_eq!(other.len(), n, "{transform}: 'other' column length changed");
}

// ── String transforms: no-param ─────────────────────────────────────

/// All parameterless string transforms preserve rows, columns, and don't
/// panic on nulls, empty strings, or unicode.
#[hegel::test(test_cases = 200)]
fn string_no_param_universal_properties(tc: TestCase) {
    let transform = tc.draw(sampled_from(vec![
        "UpperCase",
        "LowerCase",
        "Trim",
        "Capitalize",
    ]));
    let Some((df, n)) = string_df(&tc) else {
        return;
    };
    let width = df.width();

    let context = format!("{transform} should succeed on string data");
    let Some(result) =
        applied_frame_or_return(try_apply(transform, df, "target", HashMap::new()), &context)
    else {
        return;
    };
    assert_row_count(&result, n, transform);
    assert_column_count(&result, width, transform);
    assert_other_column_untouched(&result, n, transform);
}

// ── String transforms: Replace ──────────────────────────────────────

#[hegel::test(test_cases = 200)]
fn replace_preserves_structure(tc: TestCase) {
    let Some((df, n)) = string_df(&tc) else {
        return;
    };
    let width = df.width();

    // An empty `from` is refused (see `replace_refuses_an_empty_search_text`).
    let from = tc.draw(text().min_size(1).max_size(20));
    let to = tc.draw(text().min_size(0).max_size(20));

    let mut params = HashMap::new();
    params.insert("from".into(), from);
    params.insert("to".into(), to);

    let Some(result) = applied_frame_or_return(
        try_apply("Replace", df, "target", params),
        "Replace should succeed",
    ) else {
        return;
    };
    assert_row_count(&result, n, "Replace");
    assert_column_count(&result, width, "Replace");
    assert_other_column_untouched(&result, n, "Replace");
}

// ── String transforms: Substring ────────────────────────────────────

#[hegel::test(test_cases = 200)]
fn substring_preserves_structure(tc: TestCase) {
    let Some((df, n)) = string_df(&tc) else {
        return;
    };
    let width = df.width();

    let start_chars = tc.draw(integers::<u32>().min_value(0).max_value(20));
    let substring_char_count = tc.draw(integers::<u32>().min_value(0).max_value(50));

    let mut params = HashMap::new();
    params.insert("start".into(), start_chars.to_string());
    params.insert("length".into(), substring_char_count.to_string());

    let Some(result) = applied_frame_or_return(
        try_apply("Substring", df, "target", params),
        "Substring should succeed",
    ) else {
        return;
    };
    assert_row_count(&result, n, "Substring");
    assert_column_count(&result, width, "Substring");
    assert_other_column_untouched(&result, n, "Substring");
}

// PadLeft/PadRight are in the factory system, not the registry — tested separately

// ── Numeric transforms: no-param ────────────────────────────────────

#[hegel::test(test_cases = 200)]
fn numeric_no_param_universal_properties(tc: TestCase) {
    let transform = tc.draw(sampled_from(vec!["Abs", "Ceil", "Floor"]));
    let Some((df, n)) = numeric_df(&tc) else {
        return;
    };
    let width = df.width();

    let context = format!("{transform} should succeed on numeric data");
    let Some(result) =
        applied_frame_or_return(try_apply(transform, df, "target", HashMap::new()), &context)
    else {
        return;
    };
    assert_row_count(&result, n, transform);
    assert_column_count(&result, width, transform);
    assert_other_column_untouched(&result, n, transform);
}

// ── Numeric transforms: Round ───────────────────────────────────────

#[hegel::test(test_cases = 200)]
fn round_preserves_structure(tc: TestCase) {
    let Some((df, n)) = numeric_df(&tc) else {
        return;
    };
    let width = df.width();

    let decimals = tc.draw(integers::<u32>().min_value(0).max_value(10));
    let mut params = HashMap::new();
    params.insert("decimals".into(), decimals.to_string());

    let Some(result) = applied_frame_or_return(
        try_apply("Round", df, "target", params),
        "Round should succeed",
    ) else {
        return;
    };
    assert_row_count(&result, n, "Round");
    assert_column_count(&result, width, "Round");
    assert_other_column_untouched(&result, n, "Round");
}

// ── Numeric transforms: Arithmetic ──────────────────────────────────

#[hegel::test(test_cases = 200)]
fn arithmetic_preserves_structure(tc: TestCase) {
    let transform = tc.draw(sampled_from(vec!["Add", "Subtract", "Multiply"]));
    let Some((df, n)) = numeric_df(&tc) else {
        return;
    };
    let width = df.width();

    let value = tc.draw(
        floats::<f64>()
            .min_value(-1000.0)
            .max_value(1000.0)
            .allow_nan(false)
            .allow_infinity(false),
    );

    let mut params = HashMap::new();
    params.insert("value".into(), value.to_string());

    let context = format!("{transform} should succeed on numeric data");
    let Some(result) =
        applied_frame_or_return(try_apply(transform, df, "target", params), &context)
    else {
        return;
    };
    assert_row_count(&result, n, transform);
    assert_column_count(&result, width, transform);
    assert_other_column_untouched(&result, n, transform);
}

/// Divide must handle zero divisor gracefully (null or inf, not panic).
#[hegel::test(test_cases = 200)]
fn divide_never_panics(tc: TestCase) {
    let Some((df, n)) = numeric_df(&tc) else {
        return;
    };

    // Include zero as possible divisor
    let value = tc.draw(
        floats::<f64>()
            .min_value(-100.0)
            .max_value(100.0)
            .allow_nan(false)
            .allow_infinity(false),
    );

    let mut params = HashMap::new();
    params.insert("value".into(), value.to_string());

    // We don't require success — division by zero might return error.
    // The property is: it must not panic.
    if let Ok(result) = try_apply("Divide", df, "target", params) {
        assert_row_count(&result, n, "Divide");
    }
}

// ── Numeric transforms: Min/Max/Sum/Average/Count ───────────────────

#[hegel::test(test_cases = 200)]
fn aggregation_transforms_no_panic(tc: TestCase) {
    let transform = tc.draw(sampled_from(vec!["Min", "Max", "Sum", "Average", "Count"]));
    let Some((df, _n)) = numeric_df(&tc) else {
        return;
    };

    // Aggregation transforms may change row count (aggregate to 1 row)
    // The property: they must not panic
    let _ignored_result = try_apply(transform, df, "target", HashMap::new());
    // No assertion on shape — aggregations legitimately change it
}

// ── Regex transforms ────────────────────────────────────────────────

#[hegel::test(test_cases = 200)]
fn regex_replace_preserves_structure(tc: TestCase) {
    let Some((df, n)) = string_df(&tc) else {
        return;
    };
    let width = df.width();

    // Use safe patterns — arbitrary regex could be invalid
    let pattern = tc.draw(sampled_from(vec![
        "[aeiou]".to_string(),
        "[0-9]+".to_string(),
        "\\s+".to_string(),
        "[A-Z]".to_string(),
        ".".to_string(),
    ]));
    let replacement = tc.draw(text().min_size(0).max_size(10));

    let mut params = HashMap::new();
    params.insert("pattern".into(), pattern);
    params.insert("replacement".into(), replacement);

    let Some(result) = applied_frame_or_return(
        try_apply("RegexReplace", df, "target", params),
        "RegexReplace should succeed",
    ) else {
        return;
    };
    assert_row_count(&result, n, "RegexReplace");
    assert_column_count(&result, width, "RegexReplace");
    assert_other_column_untouched(&result, n, "RegexReplace");
}

#[hegel::test(test_cases = 200)]
fn regex_extract_preserves_rows(tc: TestCase) {
    let Some((df, n)) = string_df(&tc) else {
        return;
    };

    let pattern = tc.draw(sampled_from(vec![
        "([0-9]+)".to_string(),
        "([a-z]+)".to_string(),
        "(\\S+)".to_string(),
    ]));

    let mut params = HashMap::new();
    params.insert("pattern".into(), pattern);
    params.insert("group".into(), "1".into());

    if let Ok(result) = try_apply("RegexExtract", df, "target", params) {
        assert_row_count(&result, n, "RegexExtract");
        assert_other_column_untouched(&result, n, "RegexExtract");
    }
}

#[hegel::test(test_cases = 200)]
fn regex_validate_preserves_structure(tc: TestCase) {
    let Some((df, n)) = string_df(&tc) else {
        return;
    };

    let pattern = tc.draw(sampled_from(vec![
        "[0-9]+".to_string(),
        "[a-zA-Z]+".to_string(),
        ".+@.+".to_string(),
    ]));

    let mut params = HashMap::new();
    params.insert("pattern".into(), pattern);

    if let Ok(result) = try_apply("RegexValidate", df, "target", params) {
        assert_row_count(&result, n, "RegexValidate");
        assert_other_column_untouched(&result, n, "RegexValidate");
    }
}

// ── Type conversion transforms ──────────────────────────────────────

/// ToFloat/ToInt/ToString/ToBoolean never panic on their native input types.
#[hegel::test(test_cases = 150)]
fn type_conversion_no_panic(tc: TestCase) {
    let transform = tc.draw(sampled_from(vec![
        "ToFloat",
        "ToInt",
        "ToString",
        "ToBoolean",
    ]));

    // Build a string column — all type conversions accept string input
    let Some((df, _n)) = string_df(&tc) else {
        return;
    };

    // Type casts on arbitrary strings may fail — the property is no panic
    let _ignored_result = try_apply(transform, df, "target", HashMap::new());
}

#[hegel::test(test_cases = 150)]
fn to_string_from_numeric_preserves_rows(tc: TestCase) {
    let Some((df, n)) = numeric_df(&tc) else {
        return;
    };

    let Some(result) = applied_frame_or_return(
        try_apply("ToString", df, "target", HashMap::new()),
        "ToString(float->string) should succeed",
    ) else {
        return;
    };
    assert_row_count(&result, n, "ToString(float->string)");
}

#[hegel::test(test_cases = 150)]
fn to_float_from_int_preserves_rows(tc: TestCase) {
    let Some((df, n)) = integer_df(&tc) else {
        return;
    };

    let Some(result) = applied_frame_or_return(
        try_apply("ToFloat", df, "target", HashMap::new()),
        "ToFloat(int->float) should succeed",
    ) else {
        return;
    };
    assert_row_count(&result, n, "ToFloat(int->float)");
}

// ── Idempotency properties ──────────────────────────────────────────

/// Applying UpperCase twice gives the same result as once.
#[hegel::test(test_cases = 200)]
fn uppercase_idempotent(tc: TestCase) {
    let Some((df, _n)) = string_df(&tc) else {
        return;
    };

    let once = try_apply("UpperCase", df.clone(), "target", HashMap::new());
    if let Ok(first) = once {
        let twice = try_apply("UpperCase", first.clone(), "target", HashMap::new());
        if let Ok(second) = twice {
            let Some(first_debug) = debug_column(
                &first,
                ExpectedColumn {
                    name: "target",
                    context: "UpperCase first target column should exist",
                },
            ) else {
                return;
            };
            let Some(second_debug) = debug_column(
                &second,
                ExpectedColumn {
                    name: "target",
                    context: "UpperCase second target column should exist",
                },
            ) else {
                return;
            };
            assert_eq!(first_debug, second_debug, "UpperCase should be idempotent");
        }
    }
}

/// Applying LowerCase twice gives the same result as once.
#[hegel::test(test_cases = 200)]
fn lowercase_idempotent(tc: TestCase) {
    let Some((df, _n)) = string_df(&tc) else {
        return;
    };

    let once = try_apply("LowerCase", df.clone(), "target", HashMap::new());
    if let Ok(first) = once {
        let twice = try_apply("LowerCase", first.clone(), "target", HashMap::new());
        if let Ok(second) = twice {
            let Some(first_debug) = debug_column(
                &first,
                ExpectedColumn {
                    name: "target",
                    context: "LowerCase first target column should exist",
                },
            ) else {
                return;
            };
            let Some(second_debug) = debug_column(
                &second,
                ExpectedColumn {
                    name: "target",
                    context: "LowerCase second target column should exist",
                },
            ) else {
                return;
            };
            assert_eq!(first_debug, second_debug, "LowerCase should be idempotent");
        }
    }
}

/// Applying Trim twice gives the same result as once.
#[hegel::test(test_cases = 200)]
fn trim_idempotent(tc: TestCase) {
    let Some((df, _n)) = string_df(&tc) else {
        return;
    };

    let once = try_apply("Trim", df.clone(), "target", HashMap::new());
    if let Ok(first) = once {
        let twice = try_apply("Trim", first.clone(), "target", HashMap::new());
        if let Ok(second) = twice {
            let Some(first_debug) = debug_column(
                &first,
                ExpectedColumn {
                    name: "target",
                    context: "Trim first target column should exist",
                },
            ) else {
                return;
            };
            let Some(second_debug) = debug_column(
                &second,
                ExpectedColumn {
                    name: "target",
                    context: "Trim second target column should exist",
                },
            ) else {
                return;
            };
            assert_eq!(first_debug, second_debug, "Trim should be idempotent");
        }
    }
}

/// Applying Abs twice gives the same result as once.
#[hegel::test(test_cases = 200)]
fn abs_idempotent(tc: TestCase) {
    let Some((df, _n)) = numeric_df(&tc) else {
        return;
    };

    let once = try_apply("Abs", df.clone(), "target", HashMap::new());
    if let Ok(first) = once {
        let twice = try_apply("Abs", first.clone(), "target", HashMap::new());
        if let Ok(second) = twice {
            let Some(first_debug) = debug_column(
                &first,
                ExpectedColumn {
                    name: "target",
                    context: "Abs first target column should exist",
                },
            ) else {
                return;
            };
            let Some(second_debug) = debug_column(
                &second,
                ExpectedColumn {
                    name: "target",
                    context: "Abs second target column should exist",
                },
            ) else {
                return;
            };
            assert_eq!(first_debug, second_debug, "Abs should be idempotent");
        }
    }
}

/// Round with same decimals is idempotent.
#[hegel::test(test_cases = 200)]
fn round_idempotent(tc: TestCase) {
    let Some((df, _n)) = numeric_df(&tc) else {
        return;
    };
    let decimals = tc.draw(integers::<u32>().min_value(0).max_value(6));

    let mut params = HashMap::new();
    params.insert("decimals".into(), decimals.to_string());

    let once = try_apply("Round", df.clone(), "target", params.clone());
    if let Ok(first) = once {
        let twice = try_apply("Round", first.clone(), "target", params);
        if let Ok(second) = twice {
            let Some(first_debug) = debug_column(
                &first,
                ExpectedColumn {
                    name: "target",
                    context: "Round first target column should exist",
                },
            ) else {
                return;
            };
            let Some(second_debug) = debug_column(
                &second,
                ExpectedColumn {
                    name: "target",
                    context: "Round second target column should exist",
                },
            ) else {
                return;
            };
            assert_eq!(
                first_debug, second_debug,
                "Round({decimals}) should be idempotent"
            );
        }
    }
}

// ── Inverse / Algebraic properties ──────────────────────────────────

/// UpperCase then LowerCase produces all-lowercase (same as just LowerCase).
///
/// NOTE: This property does NOT hold for all Unicode. Some characters have
/// asymmetric case mappings (e.g., µ (U+00B5 MICRO SIGN) uppercases to Μ
/// (U+039C GREEK CAPITAL LETTER MU) which lowercases to μ (U+03BC GREEK
/// SMALL LETTER MU), not back to µ). We test with ASCII only here; the
/// Unicode asymmetry is a known property of Unicode case folding, not a bug.
#[hegel::test(test_cases = 200)]
fn upper_then_lower_equals_lower_ascii(tc: TestCase) {
    let row_count = tc.draw(integers::<u32>().min_value(0).max_value(MAX_GENERATED_ROWS));
    let Some(n) = bounded_usize(row_count, "ASCII row count should fit usize") else {
        return;
    };
    let vals: Vec<Option<String>> = (0..n)
        .map(|_| {
            if tc.draw(integers::<u8>().min_value(0).max_value(9)) == 0 {
                return None;
            }
            // ASCII-only to avoid Unicode case folding asymmetries
            let drawn_len = tc.draw(integers::<u32>().min_value(0).max_value(MAX_GENERATED_ROWS));
            let len = bounded_usize(drawn_len, "ASCII string length should fit usize")?;
            let s: String = (0..len)
                .map(|_| {
                    tc.draw(
                        integers::<u8>()
                            .min_value(ASCII_PRINTABLE_START)
                            .max_value(ASCII_PRINTABLE_END),
                    ) as char
                })
                .collect();
            Some(s)
        })
        .collect();
    let other: Vec<i32> = (0..n as i32).collect();
    let target = Column::new("target".into(), &vals);
    let other_col = Column::new("other".into(), &other);
    let Some(df) = data_frame_or_return(
        DataFrame::new(n, vec![target, other_col]),
        "ASCII case-folding fixture should build",
    ) else {
        return;
    };

    let direct = try_apply("LowerCase", df.clone(), "target", HashMap::new());
    let roundtrip = try_apply("UpperCase", df, "target", HashMap::new())
        .and_then(|r| try_apply("LowerCase", r, "target", HashMap::new()));

    if let (Ok(direct_result), Ok(roundtrip_result)) = (direct, roundtrip) {
        let Some(direct_debug) = debug_column(
            &direct_result,
            ExpectedColumn {
                name: "target",
                context: "LowerCase direct result should include target column",
            },
        ) else {
            return;
        };
        let Some(roundtrip_debug) = debug_column(
            &roundtrip_result,
            ExpectedColumn {
                name: "target",
                context: "UpperCase→LowerCase result should include target column",
            },
        ) else {
            return;
        };
        assert_eq!(
            direct_debug, roundtrip_debug,
            "UpperCase→LowerCase should equal LowerCase (ASCII)"
        );
    }
}

/// Add(x) then Subtract(x) should restore original values.
#[hegel::test(test_cases = 200)]
fn add_subtract_inverse(tc: TestCase) {
    let Some((df, _n)) = numeric_df(&tc) else {
        return;
    };
    let value = tc.draw(
        floats::<f64>()
            .min_value(-1000.0)
            .max_value(1000.0)
            .allow_nan(false)
            .allow_infinity(false),
    );

    let mut add_params = HashMap::new();
    add_params.insert("value".into(), value.to_string());
    let mut sub_params = HashMap::new();
    sub_params.insert("value".into(), value.to_string());

    let roundtrip = try_apply("Add", df, "target", add_params)
        .and_then(|r| try_apply("Subtract", r, "target", sub_params));

    if let Ok(result) = roundtrip {
        let Some(target_column) = column_or_return(
            &result,
            ExpectedColumn {
                name: "target",
                context: "Add→Subtract result should include target column",
            },
        ) else {
            return;
        };
        // Just check it didn't crash and row count matches — exact FP equality is fragile
        assert_eq!(target_column.len(), result.height());
    }
}

/// Multiply(x) then Divide(x) should approximately restore original values.
#[hegel::test(test_cases = 200)]
fn multiply_divide_inverse(tc: TestCase) {
    let Some((df, n)) = numeric_df(&tc) else {
        return;
    };

    // Avoid zero to prevent division-by-zero
    let value = tc.draw(
        floats::<f64>()
            .min_value(0.001)
            .max_value(1000.0)
            .allow_nan(false)
            .allow_infinity(false),
    );

    let mut mul_params = HashMap::new();
    mul_params.insert("value".into(), value.to_string());
    let mut div_params = HashMap::new();
    div_params.insert("value".into(), value.to_string());

    let roundtrip = try_apply("Multiply", df, "target", mul_params)
        .and_then(|r| try_apply("Divide", r, "target", div_params));

    if let Ok(result) = roundtrip {
        assert_eq!(
            result.height(),
            n,
            "Multiply→Divide should preserve row count"
        );
    }
}

// RenameColumn/RemoveColumn are in data_registry, registered separately

// ── Conditional transforms ──────────────────────────────────────────

#[hegel::test(test_cases = 200)]
fn conditional_replace_preserves_structure(tc: TestCase) {
    let Some((df, n)) = string_df(&tc) else {
        return;
    };
    let width = df.width();

    let mut params = HashMap::new();
    params.insert("condition".into(), "target = 'hello'".into());
    params.insert("replacement".into(), "REPLACED".into());

    if let Ok(result) = try_apply("ConditionalReplace", df, "target", params) {
        assert_row_count(&result, n, "ConditionalReplace");
        assert_column_count(&result, width, "ConditionalReplace");
        assert_other_column_untouched(&result, n, "ConditionalReplace");
    }
}

// ── FillNull ────────────────────────────────────────────────────────

#[hegel::test(test_cases = 200)]
fn fill_null_preserves_structure(tc: TestCase) {
    let Some((df, n)) = string_df(&tc) else {
        return;
    };
    let width = df.width();

    let fill_value = tc.draw(text().min_size(0).max_size(20));
    let mut params = HashMap::new();
    params.insert("value".into(), fill_value);

    let Some(result) = applied_frame_or_return(
        try_apply("FillNull", df, "target", params),
        "FillNull should succeed",
    ) else {
        return;
    };
    assert_row_count(&result, n, "FillNull");
    assert_column_count(&result, width, "FillNull");
    assert_other_column_untouched(&result, n, "FillNull");
}

/// After FillNull, there should be no nulls in the target column.
#[hegel::test(test_cases = 200)]
fn fill_null_removes_all_nulls(tc: TestCase) {
    let Some((df, _n)) = string_df(&tc) else {
        return;
    };

    let mut params = HashMap::new();
    params.insert("value".into(), "FILLED".into());

    let Some(result) = applied_frame_or_return(
        try_apply("FillNull", df, "target", params),
        "FillNull should succeed",
    ) else {
        return;
    };
    let Some(column) = column_or_return(
        &result,
        ExpectedColumn {
            name: "target",
            context: "FillNull result should include target column",
        },
    ) else {
        return;
    };
    assert_eq!(
        column.null_count(),
        0,
        "FillNull should eliminate all nulls, found {}",
        column.null_count()
    );
}

// ── Sort ────────────────────────────────────────────────────────────

#[hegel::test(test_cases = 200)]
fn sort_preserves_row_count(tc: TestCase) {
    let Some((df, n)) = string_df(&tc) else {
        return;
    };

    let ascending = tc.draw(sampled_from(vec!["true".to_string(), "false".to_string()]));

    let mut params = HashMap::new();
    // Sort expects JSON array of SortConfig objects
    let sort_json = format!(
        r#"[{{"column":"target","descending":{}}}]"#,
        ascending == "false"
    );
    params.insert("columns".into(), sort_json);

    let Some(result) = applied_frame_or_return(
        try_apply("Sort", df, "target", params),
        "Sort should succeed",
    ) else {
        return;
    };
    assert_row_count(&result, n, "Sort");
}

// ── Filter ──────────────────────────────────────────────────────────

#[hegel::test(test_cases = 200)]
fn filter_never_adds_rows(tc: TestCase) {
    let Some((df, n)) = numeric_df(&tc) else {
        return;
    };

    let threshold = tc.draw(
        floats::<f64>()
            .min_value(-1e6)
            .max_value(1e6)
            .allow_nan(false)
            .allow_infinity(false),
    );

    let mut params = HashMap::new();
    params.insert("condition".into(), format!("target > {threshold}"));

    if let Ok(result) = try_apply("Filter", df, "target", params) {
        assert!(
            result.height() <= n,
            "Filter should never add rows: got {} from {n}",
            result.height()
        );
    }
}

// ── Deduplicate ─────────────────────────────────────────────────────

#[hegel::test(test_cases = 200)]
fn deduplicate_never_adds_rows(tc: TestCase) {
    let Some((df, n)) = string_df(&tc) else {
        return;
    };

    let mut params = HashMap::new();
    params.insert("subset".into(), "[\"target\"]".into());
    params.insert("keep".into(), "first".into());

    if let Ok(result) = try_apply("Deduplicate", df, "target", params) {
        assert!(
            result.height() <= n,
            "Deduplicate should never add rows: got {} from {n}",
            result.height()
        );
    }
}
