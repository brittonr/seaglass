use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn printf_formats_like_c() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("id" => [Some(7_i64), Some(-42), None], "v" => [3.14159_f64, -2.5, 1.0], "s" => ["ab", "longer", "x"])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let text = |sql: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        let result = engine.execute_sql(sql)?;
        Ok(result.columns()[0].str()?.iter().map(|value| value.map(str::to_string)).collect())
    };
    assert_eq!(
        text("SELECT PRINTF('%05d|%-6s|%.2f|%x', id, s, v, id) FROM t")?,
        [Some("00007|ab    |3.14|7".into()), Some("-0042|longer|-2.50|ffffffffffffffd6".into()), None]
    );
    assert_eq!(text("SELECT PRINTF('%+d %8.3f %e', id, v, v) FROM t")?[0].as_deref(), Some("+7    3.142 3.141590e+00"));
    assert_eq!(text("SELECT PRINTF('100%%')")?, [Some("100%".into())]);
    for (sql, expected) in [
        ("SELECT PRINTF('%d') FROM t", "1 conversions but 0 arguments"),
        ("SELECT PRINTF('%q', id) FROM t", "unsupported conversion %q"),
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains(expected), "{sql}: {error}");
    }
    Ok(())
}

#[test]
fn format_uses_fmt_style_placeholders() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("name" => [Some("ann"), None], "x" => [3.14159_f64, 2.0], "n" => [7_i64, 42])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let text = |sql: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        let result = engine.execute_sql(sql)?;
        Ok(result.columns()[0].str()?.iter().map(|value| value.map(str::to_string)).collect())
    };
    assert_eq!(text("SELECT FORMAT('{} has {:.2f}', name, x) FROM t")?, [Some("ann has 3.14".into()), None]);
    assert_eq!(text("SELECT FORMAT('{1}-{0}', name, n) FROM t")?[0].as_deref(), Some("7-ann"));
    assert_eq!(text("SELECT FORMAT('[{:>4}][{:*^6}]', n, n) FROM t")?[1].as_deref(), Some("[  42][**42**]"));
    assert_eq!(text("SELECT FORMAT('{{x}} {}', n) FROM t")?[0].as_deref(), Some("{x} 7"));
    for (sql, expected) in [
        ("SELECT FORMAT('{} {}', n) FROM t", "reads argument 1 but only 1 follow it"),
        ("SELECT FORMAT('{:q}', n) FROM t", "supported field specs"),
        ("SELECT FORMAT('oops }', n) FROM t", "must be written '}}'"),
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains(expected), "{sql}: {error}");
    }
    Ok(())
}

#[test]
fn printf_octal_and_general_conversions() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let text = |sql: &str| -> Result<Option<String>, Box<dyn std::error::Error>> {
        let result = engine.execute_sql(sql)?;
        Ok(result.columns()[0].str()?.get(0).map(str::to_string))
    };
    for (sql, expected) in [
        ("SELECT FORMAT('{:.2}', 1.23456)", "1.2"),
        ("SELECT FORMAT('{:#o}', 8)", "010"),
        ("SELECT FORMAT('{:#o}', 0)", "0"),
        ("SELECT FORMAT('{:,8d}', 1234)", "   1,234"),
        ("SELECT FORMAT('{:=5}', -42)", "-  42"),
        ("SELECT FORMAT('{:0=5}', -42)", "-0042"),
        ("SELECT FORMAT('{:*=5}', -42)", "-**42"),
        ("SELECT FORMAT('{0:{1}}', 42, 5)", "   42"),
        ("SELECT FORMAT('{:{}}', 42, 5)", "   42"),
        ("SELECT FORMAT('{0:.{1}f}', 1.234, 2)", "1.23"),
        ("SELECT FORMAT('{:s}', DATE '2024-03-05')", "2024-03-05"),
        ("SELECT FORMAT('{:.4s}', DATE '2024-01-01')", "2024"),
        ("SELECT FORMAT('{:.4}', DATE '2024-01-01')", "2024"),
        ("SELECT FORMAT('{:s}', TIME '10:20:30')", "10:20:30"),
        ("SELECT FORMAT('{:s}', TIMESTAMP '2024-03-05 10:20:30')", "2024-03-05 10:20:30"),
        ("SELECT FORMAT('{:d}', true)", "1"),
        ("SELECT FORMAT('{:d}', false)", "0"),
        ("SELECT FORMAT('{:x}', true)", "1"),
        ("SELECT FORMAT('{:b}', false)", "0"),
        ("SELECT FORMAT('{:#b}', 5)", "0b101"),
        ("SELECT FORMAT('{:.2}', 123.456)", "1.2e+02"),
        ("SELECT FORMAT('{:.2}', 0.001234)", "0.0012"),
        ("SELECT FORMAT('{:.2}', 1.0)", "1.0"),
        ("SELECT FORMAT('{:.0}', 1.6)", "2"),
        ("SELECT PRINTF('%o', 8)", "10"),
        ("SELECT PRINTF('%o', 0)", "0"),
        ("SELECT PRINTF('%o', -1)", "1777777777777777777777"),
        ("SELECT PRINTF('%5o', 8)", "   10"),
        ("SELECT PRINTF('%g', 1234.5)", "1234.5"),
        ("SELECT PRINTF('%g', 0.0)", "0"),
        ("SELECT PRINTF('%g', 0.0001234)", "0.0001234"),
        ("SELECT PRINTF('%g', 0.00001234)", "1.234e-05"),
        ("SELECT PRINTF('%g', 1234567.0)", "1.23457e+06"),
        ("SELECT PRINTF('%.3g', 1234.5)", "1.23e+03"),
        ("SELECT PRINTF('%.3g', 0.00012345)", "0.000123"),
        ("SELECT PRINTF('%10.4g', -12.3456)", "    -12.35"),
        ("SELECT PRINTF('%g', 100.0)", "100"),
        ("SELECT PRINTF('%g', -0.5)", "-0.5"),
        ("SELECT PRINTF('%b', 5)", "101"),
        ("SELECT PRINTF('%b', 0)", "0"),
        ("SELECT PRINTF('%b', -1)", "1111111111111111111111111111111111111111111111111111111111111111"),
        ("SELECT PRINTF('%5b', 5)", "  101"),
        ("SELECT PRINTF('%c', 65)", "A"),
        ("SELECT PRINTF('%5c', 66)", "    B"),
        ("SELECT PRINTF('%-5c|', 65)", "    A|"),
        ("SELECT PRINTF('%#x', 255)", "0xff"),
        ("SELECT PRINTF('%#X', 255)", "0XFF"),
        ("SELECT PRINTF('%#o', 8)", "010"),
        ("SELECT PRINTF('%#o', 0)", "0"),
        ("SELECT PRINTF('%#b', 5)", "0b101"),
        ("SELECT PRINTF('%#b', 0)", "0"),
        ("SELECT PRINTF('%#010x', 255)", "0x000000ff"),
        ("SELECT PRINTF('%u', 5)", "5"),
        ("SELECT PRINTF('%u', -1)", "18446744073709551615"),
        ("SELECT PRINTF('%n', -1)", "18446744073709551615"),
        ("SELECT PRINTF('%+u', 5)", "+5"),
        ("SELECT PRINTF('%05u', 5)", "00005"),
        ("SELECT PRINTF('%ld', 5)", "5"),
        ("SELECT PRINTF('%llu', 5)", "5"),
        ("SELECT PRINTF('%*d', 5, 42)", "   42"),
        ("SELECT PRINTF('%*d', -5, 42)", "42   "),
        ("SELECT PRINTF('%.*f', 2, 1.234)", "1.23"),
        ("SELECT PRINTF('%*.*f', 8, 2, 1.234)", "    1.23"),
        ("SELECT PRINTF('%2$s %1$d', 7, 'x')", "x 7"),
        ("SELECT PRINTF('%2$s', 'x', 'y')", "y"),
        ("SELECT PRINTF('%.3d', 5)", "005"),
        ("SELECT PRINTF('%.3x', 5)", "005"),
        ("SELECT PRINTF('%8.3d', 5)", "     005"),
        ("SELECT PRINTF('%#.3x', 5)", "0x005"),
        ("SELECT PRINTF('%f', 'NaN'::DOUBLE)", "nan"),
        ("SELECT PRINTF('%e', 'NaN'::DOUBLE)", "nan"),
        ("SELECT PRINTF('%g', 'NaN'::DOUBLE)", "nan"),
        ("SELECT PRINTF('%8f', 'NaN'::DOUBLE)", "     nan"),
        ("SELECT PRINTF('%+8f', 'NaN'::DOUBLE)", "    +nan"),
        ("SELECT PRINTF('%d', true)", "1"),
        ("SELECT PRINTF('%x', false)", "0"),
        ("SELECT PRINTF('%s', true)", "true"),
        ("SELECT PRINTF('%s', DATE '2024-03-05')", "2024-03-05"),
        ("SELECT PRINTF('%s', TIME '10:20:30')", "10:20:30"),
        ("SELECT PRINTF('%s', TIMESTAMP '2024-03-05 10:20:30')", "2024-03-05 10:20:30"),
    ] {
        assert_eq!(text(sql)?.as_deref(), Some(expected), "{sql}");
    }
    Ok(())
}

#[test]
fn format_rejects_incompatible_type_specifiers() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT FORMAT('{:.2}', 12)",
        "SELECT FORMAT('{:.2f}', 12)",
        "SELECT FORMAT('{:d}', 1.5)",
        "SELECT FORMAT('{:s}', 12)",
        "SELECT FORMAT('{:f}', 12)",
        "SELECT FORMAT('{:x}', 1.5)",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn printf_requires_one_based_positions() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    assert!(engine.execute_sql("SELECT PRINTF('%0$s', 'value')").is_err());
    let result = engine.execute_sql("SELECT PRINTF('%1$s', 'value') AS v")?;
    assert_eq!(result.column("v")?.str()?.get(0), Some("value"));
    for format in [
        format!("%{}$s", "9".repeat(40)),
        format!("%{}$*d", usize::MAX),
        format!("%{}$.*f", usize::MAX),
        format!("%{}$s %s", usize::MAX),
    ] {
        assert!(engine.execute_sql(&format!("SELECT PRINTF('{format}', 1)")).is_err(), "extreme position {format}");
    }
    Ok(())
}

#[test]
fn format_rejects_signed_argument_indices() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT FORMAT('{+0}', 1)",
        "SELECT FORMAT('{0:{+1}}', 1, 5)",
        "SELECT FORMAT('{0:.{+1}f}', 1.25, 2)",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn printf_unsigned_boundaries_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let duck = duckdb::Connection::open_in_memory()?;
    let cast = engine.execute_sql("SELECT CAST('18446744073709551615' AS UBIGINT) AS v")?;
    assert_eq!(cast.column("v")?.u64()?.get(0), Some(u64::MAX));
    let invalid = engine.execute_sql("SELECT CAST('-1' AS UBIGINT) AS negative, CAST('18446744073709551616' AS UBIGINT) AS overflow")?;
    assert_eq!(invalid.column("negative")?.u64()?.get(0), None);
    assert_eq!(invalid.column("overflow")?.u64()?.get(0), None);
    let lowercase = engine.execute_sql("SELECT CAST('42' AS ubigint) AS v")?;
    assert_eq!(lowercase.column("v")?.u64()?.get(0), Some(42));
    for sql in ["SELECT CAST('42' AS UBIGINT(8))", "SELECT CAST('42' AS custom.UBIGINT)"] {
        assert!(engine.execute_sql(sql).is_err(), "unsupported type shape: {sql}");
    }
    for conversion in ["d", "i", "u", "n", "x", "X", "o", "b", "c"] {
        let value = if conversion == "c" { u64::MAX - 190 } else { u64::MAX };
        let input = polars::df!("n" => [value])?;
        engine.register_table("unsigned_inputs", &input)?;
        let sql = format!("SELECT PRINTF('%{conversion}', CAST('{value}' AS UBIGINT)) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&format!("SELECT PRINTF('%{conversion}', n) AS v FROM unsigned_inputs"))?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{conversion}");
    }
    Ok(())
}

#[test]
fn printf_rejects_incompatible_argument_types() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT PRINTF('%d', 1.5)",
        "SELECT PRINTF('%x', 1.5)",
        "SELECT PRINTF('%c', 1.5)",
        "SELECT PRINTF('%u', 1.5)",
        "SELECT PRINTF('%f', 1)",
        "SELECT PRINTF('%s', 1)",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn format_rejects_invalid_dynamic_width_and_precision() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT FORMAT('{0:{1}}', 42, -5)",
        "SELECT FORMAT('{0:.{1}f}', 1.234, -1)",
        "SELECT FORMAT('{0:{1}}', 42, NULL)",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn dynamic_format_sizes_are_bounded_before_narrowing() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let decimal = format!("1.{}", "0".repeat(1024));
    let right = format!("{}1", " ".repeat(1023));
    let left = format!("1{}", " ".repeat(1023));
    for (sql, expected) in [
        ("SELECT FORMAT('{0:.{1}f}', 1.0, 9223372036854775807) AS v", decimal.as_str()),
        ("SELECT PRINTF('%.*f', 9223372036854775807, 1.0) AS v", decimal.as_str()),
        ("SELECT FORMAT('{0:{1}}', 1, 9223372036854775807) AS v", right.as_str()),
        ("SELECT PRINTF('%*d', -9223372036854775808, 1) AS v", left.as_str()),
    ] {
        let result = engine.execute_sql(sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected), "{sql}");
    }
    for inputs in [
        polars::df!("size" => [u64::MAX, 0, 2])?,
        polars::df!("size" => [u128::MAX, 0, 2])?,
    ] {
        engine.register_table("format_inputs", &inputs)?;
        let precision = [Some(decimal.as_str()), Some("1"), Some("1.00")];
        let width = [Some(right.as_str()), Some("1"), Some(" 1")];
        for (expression, expected) in [
            ("FORMAT('{0:.{1}f}', 1.0, size)", precision),
            ("PRINTF('%.*f', size, 1.0)", precision),
            ("FORMAT('{0:{1}}', 1, size)", width),
            ("PRINTF('%*d', size, 1)", width),
        ] {
            let result = engine.execute_sql(&format!("SELECT {expression} AS v FROM format_inputs"))?;
            assert_eq!(result.column("v")?.str()?.iter().collect::<Vec<_>>(), expected, "{expression}");
        }
    }
    Ok(())
}

#[test]
fn format_rejects_overflowing_literal_width_and_precision() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let overflow = "9".repeat(40);
    for spec in [format!("{{:{overflow}}}"), format!("{{:.{overflow}f}}") ] {
        let sql = format!("SELECT FORMAT('{spec}', 1.25)");
        assert!(engine.execute_sql(&sql).is_err(), "overflowing spec {spec}");
    }
    Ok(())
}

#[test]
fn nan_text_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT CAST('NaN'::DOUBLE AS VARCHAR) AS v",
        "SELECT FORMAT('{}', 'NaN'::DOUBLE) AS v",
        "SELECT FORMAT('{:.2}', 'NaN'::DOUBLE) AS v",
    ] {
        let result = engine.execute_sql(sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some("nan"), "{sql}");
    }
    Ok(())
}

#[test]
fn format_rejects_boolean_precision() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    assert!(engine.execute_sql("SELECT FORMAT('{:.2}', true) AS v").is_err());
    Ok(())
}

#[test]
fn printf_rejects_null_dynamic_width_and_precision() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT PRINTF('%*d', NULL, 42)",
        "SELECT PRINTF('%.*f', NULL, 1.234)",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn dynamic_width_and_precision_reject_booleans() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT FORMAT('{0:{1}}', 42, true) AS v",
        "SELECT FORMAT('{0:.{1}f}', 1.234, true) AS v",
        "SELECT PRINTF('%*d', true, 42) AS v",
        "SELECT PRINTF('%.*f', true, 1.234) AS v",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn format_equals_alignment_requires_numeric_values() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    assert!(engine.execute_sql("SELECT FORMAT('{:=5}', 'a') AS v").is_err());
    let result = engine.execute_sql("SELECT FORMAT('{:=5}', true) AS v")?;
    assert_eq!(result.column("v")?.str()?.get(0), Some("true "));
    Ok(())
}

#[test]
fn format_requires_thousands_before_width() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    assert!(engine.execute_sql("SELECT FORMAT('{:8,d}', 1234) AS v").is_err());
    let result = engine.execute_sql("SELECT FORMAT('{:,8d}', 1234) AS v")?;
    assert_eq!(result.column("v")?.str()?.get(0), Some("   1,234"));
    Ok(())
}

#[test]
fn format_numeric_flags_require_numeric_values() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT FORMAT('{:05}', 'a') AS v",
        "SELECT FORMAT('{:+}', 'a') AS v",
        "SELECT FORMAT('{:#}', 'a') AS v",
        "SELECT FORMAT('{:-5}', 'a') AS v",
        "SELECT FORMAT('{: 5}', 'a') AS v",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql}");
    }
    let result = engine.execute_sql("SELECT FORMAT('{:0>5}', 'a') AS v")?;
    assert_eq!(result.column("v")?.str()?.get(0), Some("0000a"));
    Ok(())
}

#[test]
fn format_boolean_flags_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    assert!(engine.execute_sql("SELECT FORMAT('{:+}', true) AS v").is_err());
    let result = engine.execute_sql("SELECT FORMAT('{:05}', true) AS v")?;
    assert_eq!(result.column("v")?.str()?.get(0), Some("true0"));
    let alternate = engine.execute_sql("SELECT FORMAT('{:#}', true) AS v")?;
    assert_eq!(alternate.column("v")?.str()?.get(0), Some("true"));
    Ok(())
}

#[test]
fn printf_zero_padding_precedence_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let duck = duckdb::Connection::open_in_memory()?;
    for (format, value) in [
        ("%-05.3d", "42"),
        ("%0-5.3d", "42"),
        ("%-+06d", "42"),
        ("%-#08x", "42"),
        ("%-08.2f", "42.0"),
        ("%-05s", "'x'"),
        ("%-5d", "42"),
    ] {
        let sql = format!("SELECT PRINTF('{format}', {value}) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{sql}");
    }
    Ok(())
}

#[test]
fn printf_wide_integer_values_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let duck = duckdb::Connection::open_in_memory()?;
    let signed_char = i128::MIN | i128::from(b'A');
    let unsigned_char = !u128::from(u8::MAX) | u128::from(b'A');
    for (kind, input, number) in [
        ("HUGEINT", polars::df!("n" => [i128::MIN], "c" => [signed_char])?, i128::MIN.to_string()),
        ("HUGEINT", polars::df!("n" => [i128::MAX], "c" => [signed_char])?, i128::MAX.to_string()),
        ("UHUGEINT", polars::df!("n" => [u128::MAX], "c" => [unsigned_char])?, u128::MAX.to_string()),
    ] {
        engine.register_table("wide_printf_inputs", &input)?;
        for conversion in ["d", "i", "u", "n", "x", "X", "o", "b"] {
            let oracle = format!("SELECT PRINTF('%{conversion}', CAST('{number}' AS {kind}))");
            let expected: String = duck.query_row(&oracle, [], |row| row.get(0))?;
            let result = engine.execute_sql(&format!("SELECT PRINTF('%{conversion}', n) AS v FROM wide_printf_inputs"))?;
            assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{kind} %{conversion}");
        }
        let character = engine.execute_sql("SELECT PRINTF('%c', c) AS v FROM wide_printf_inputs")?;
        assert_eq!(character.column("v")?.str()?.get(0), Some("A"), "{kind} low byte");
    }
    Ok(())
}

#[test]
fn format_unsigned_128_bit_values_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let duck = duckdb::Connection::open_in_memory()?;
    let input = polars::df!("n" => [u128::MAX])?;
    engine.register_table("wide_format_inputs", &input)?;
    for format in ["{}", "{:d}", "{:,}", "{:#x}", "{:X}", "{:#o}", "{:#b}"] {
        let oracle = format!("SELECT FORMAT('{format}', CAST('{}' AS UHUGEINT))", u128::MAX);
        let expected: String = duck.query_row(&oracle, [], |row| row.get(0))?;
        let result = engine.execute_sql(&format!("SELECT FORMAT('{format}', n) AS v FROM wide_format_inputs"))?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{format}");
    }
    Ok(())
}

#[test]
fn format_scientific_nonfinite_values_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let duck = duckdb::Connection::open_in_memory()?;
    for (value, spelling) in [(f64::INFINITY, "Infinity"), (f64::NEG_INFINITY, "-Infinity"), (f64::NAN, "NaN")] {
        engine.register_table("nonfinite_format_inputs", &polars::df!("n" => [value])?)?;
        for format in ["{}", "{:f}", "{:e}", "{:E}", "{:+e}", "{:010.2e}"] {
            let oracle = format!("SELECT FORMAT('{format}', CAST('{spelling}' AS DOUBLE))");
            let expected: String = duck.query_row(&oracle, [], |row| row.get(0))?;
            let result = engine.execute_sql(&format!("SELECT FORMAT('{format}', n) AS v FROM nonfinite_format_inputs"))?;
            assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{spelling} {format}");
        }
    }
    Ok(())
}

#[test]
fn format_signed_zero_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let duck = duckdb::Connection::open_in_memory()?;
    for (spelling, value) in [("-0.0", -0.0_f64), ("0.0", 0.0_f64)] {
        engine.register_table("signed_zero_inputs", &polars::df!("n" => [value])?)?;
        for format in ["{}", "{:.2f}", "{:e}", "{:E}", "{:+08.2f}"] {
            let expected: String = duck.query_row(&format!("SELECT FORMAT('{format}', CAST('{spelling}' AS DOUBLE))"), [], |row| row.get(0))?;
            let result = engine.execute_sql(&format!("SELECT FORMAT('{format}', n) AS v FROM signed_zero_inputs"))?;
            assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{spelling} {format}");
        }
    }
    Ok(())
}

#[test]
fn printf_signed_zero_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let duck = duckdb::Connection::open_in_memory()?;
    for (spelling, value) in [("-0.0", -0.0_f64), ("0.0", 0.0_f64)] {
        engine.register_table("printf_signed_zero_inputs", &polars::df!("n" => [value])?)?;
        for format in ["%f", "%e", "%g", "%+08.2f"] {
            let expected: String = duck.query_row(&format!("SELECT PRINTF('{format}', CAST('{spelling}' AS DOUBLE))"), [], |row| row.get(0))?;
            let result = engine.execute_sql(&format!("SELECT PRINTF('{format}', n) AS v FROM printf_signed_zero_inputs"))?;
            assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{spelling} {format}");
        }
    }
    Ok(())
}
