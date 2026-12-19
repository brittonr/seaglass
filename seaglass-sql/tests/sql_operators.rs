use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

fn engine() -> Result<seaglass_sql::engine::WasmEngine, Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!("a" => [7_i64, -7, 3], "b" => [Some(2_i64), Some(2), None], "s" => ["x y", "Ab", "q"])?,
    )?;
    Ok(engine)
}

fn ints(frame: &DataFrame, name: &str) -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
    Ok(frame.column(name)?.cast(&DataType::Int64)?.i64()?.iter().collect())
}

#[test]
fn integer_division_and_bitwise_operators() -> Result<(), Box<dyn std::error::Error>> {
    let result = engine()?.execute_sql("SELECT a // 2 AS q, a & 3 AS band, a | 8 AS bor, a << 2 AS shl, a >> 1 AS shr FROM t")?;
    assert_eq!(ints(&result, "q")?, [Some(3), Some(-4), Some(1)]);
    assert_eq!(ints(&result, "band")?, [Some(3), Some(1), Some(3)]);
    assert_eq!(ints(&result, "bor")?, [Some(15), Some(-7), Some(11)]);
    assert_eq!(ints(&result, "shl")?, [Some(28), Some(-28), Some(12)]);
    // Arithmetic shift rounds toward negative infinity.
    assert_eq!(ints(&result, "shr")?, [Some(3), Some(-4), Some(1)]);
    assert!(engine()?.execute_sql("SELECT a // 0 AS q FROM t").is_err());
    Ok(())
}

#[test]
fn null_safe_equality_and_regexp() -> Result<(), Box<dyn std::error::Error>> {
    let result = engine()?.execute_sql("SELECT b <=> 2 AS eq, b <=> NULL AS null_eq, s REGEXP '^[A-Z]' AS upper FROM t")?;
    let bools = |name: &str| -> Result<Vec<Option<bool>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.bool()?.iter().collect())
    };
    assert_eq!(bools("eq")?, [Some(true), Some(true), Some(false)]);
    assert_eq!(bools("null_eq")?, [Some(false), Some(false), Some(true)]);
    assert_eq!(bools("upper")?, [Some(false), Some(true), Some(false)]);
    Ok(())
}

#[test]
fn row_values_compare_lexicographically() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let rows = |sql: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> { ints(&engine.execute_sql(sql)?, "a") };
    assert_eq!(rows("SELECT a FROM t WHERE (a, b) > (3, 0) ORDER BY a")?, [Some(3), Some(7)]);
    assert_eq!(rows("SELECT a FROM t WHERE (a, b) <= (-7, 2) ORDER BY a")?, [Some(-7)]);
    assert_eq!(rows("SELECT a FROM t WHERE (a, b) = (7, 2)")?, [Some(7)]);
    assert_eq!(rows("SELECT a FROM t WHERE (a, b) <> (7, 2) ORDER BY a")?, [Some(-7), Some(3)]);
    // NULL sorts after every value and equals another NULL, as in DuckDB.
    assert_eq!(rows("SELECT a FROM t WHERE (a, b) = (3, NULL)")?, [Some(3)]);
    assert_eq!(rows("SELECT a FROM t WHERE (a, b) = (3, 0)")?, []);
    assert!(engine.execute_sql("SELECT a FROM t WHERE (a, b) < (1, 2, 3)").is_err());
    Ok(())
}

#[test]
fn listagg_is_string_agg_with_an_empty_default_separator() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let text = |sql: &str| -> Result<Option<String>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.column("v")?.str()?.get(0).map(str::to_string))
    };
    assert_eq!(text("SELECT LISTAGG(s, ',') AS v FROM t")?.as_deref(), Some("x y,Ab,q"));
    assert_eq!(text("SELECT LISTAGG(s) AS v FROM t")?.as_deref(), Some("x yAbq"));
    assert_eq!(text("SELECT LISTAGG(s, '|') WITHIN GROUP (ORDER BY a DESC) AS v FROM t")?.as_deref(), Some("x y|q|Ab"));
    Ok(())
}

#[test]
fn order_by_all_sorts_by_every_output_column() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let result = engine.execute_sql("SELECT b, a FROM t ORDER BY ALL DESC")?;
    // NULL b sorts last; then b = 2 rows by a descending.
    assert_eq!(ints(&result, "a")?, [Some(7), Some(-7), Some(3)]);
    let ascending = engine.execute_sql("SELECT b, a FROM t ORDER BY ALL")?;
    assert_eq!(ints(&ascending, "a")?, [Some(-7), Some(7), Some(3)]);
    let union = engine.execute_sql("SELECT a FROM t UNION ALL SELECT b FROM t ORDER BY ALL")?;
    assert_eq!(ints(&union, "a")?, [Some(-7), Some(2), Some(2), Some(3), Some(7), None]);
    Ok(())
}

#[test]
fn div_keyword_and_between_symmetric() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let result = engine.execute_sql(
        "SELECT a DIV 2 AS q, a BETWEEN SYMMETRIC 5 AND -10 AS sym, a NOT BETWEEN SYMMETRIC 4 AND 1 AS outside, a BETWEEN SYMMETRIC b AND 0 AS with_null FROM t",
    )?;
    assert_eq!(ints(&result, "q")?, [Some(3), Some(-4), Some(1)]);
    let bools = |name: &str| -> Result<Vec<Option<bool>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.bool()?.iter().collect())
    };
    assert_eq!(bools("sym")?, [Some(false), Some(true), Some(true)]);
    assert_eq!(bools("outside")?, [Some(true), Some(true), Some(false)]);
    // a NULL bound makes the comparison NULL, as in PostgreSQL.
    assert_eq!(bools("with_null")?, [Some(false), Some(false), None]);
    // A column called div is still a column.
    let mut named = seaglass_sql::engine::create_engine();
    named.register_table("d", &df!("div" => [4_i64])?)?;
    assert_eq!(ints(&named.execute_sql("SELECT div, div DIV 3 AS q FROM d")?, "q")?, [Some(1)]);
    Ok(())
}

#[test]
fn prefix_tilde_is_bitwise_not() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let result = engine.execute_sql("SELECT ~a AS n, ~a * 2 AS doubled, ~(a + 1) AS grouped, ~ABS(a) AS called, ~t.a AS qualified FROM t")?;
    assert_eq!(ints(&result, "n")?, [Some(-8), Some(6), Some(-4)]);
    assert_eq!(ints(&result, "doubled")?, [Some(-16), Some(12), Some(-8)]);
    assert_eq!(ints(&result, "grouped")?, [Some(-9), Some(5), Some(-5)]);
    assert_eq!(ints(&result, "called")?, [Some(-8), Some(-8), Some(-4)]);
    assert_eq!(ints(&result, "qualified")?, [Some(-8), Some(6), Some(-4)]);
    // Infix ~ is still a regex match.
    let matched = engine.execute_sql("SELECT s ~ '^A' AS m FROM t")?;
    assert_eq!(matched.column("m")?.bool()?.iter().collect::<Vec<_>>(), [Some(false), Some(true), Some(false)]);
    Ok(())
}

#[test]
fn decode_choose_div_and_regex_flags() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let result = engine.execute_sql(
        "SELECT DIV(a, 2) AS q, \
         DECODE(b, 2, 'two', NULL, 'none', 'other') AS decoded, \
         DECODE(a, 3, 'three') AS no_default, \
         CHOOSE(2, 'x', 'y', 'z') AS chosen, CHOOSE(a, 'x', 'y', 'z') AS by_column, \
         REGEXP_REPLACE(s, '[a-z]', '#', 'gi') AS anycase, REGEXP_REPLACE(s, '[a-z]', '#', 'g') AS lower FROM t",
    )?;
    let text = |name: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.str()?.iter().map(|value| value.map(str::to_string)).collect())
    };
    assert_eq!(ints(&result, "q")?, [Some(3), Some(-4), Some(1)]);
    // NULL matches NULL in DECODE.
    assert_eq!(text("decoded")?, [Some("two".into()), Some("two".into()), Some("none".into())]);
    assert_eq!(text("no_default")?, [None, None, Some("three".into())]);
    assert_eq!(text("chosen")?, [Some("y".into()), Some("y".into()), Some("y".into())]);
    assert_eq!(text("by_column")?, [None, None, Some("z".into())]);
    assert_eq!(text("anycase")?, [Some("# #".into()), Some("##".into()), Some("#".into())]);
    assert_eq!(text("lower")?, [Some("# #".into()), Some("A#".into()), Some("#".into())]);
    // Without 'g' the call would mean first-match-only in PostgreSQL; refuse it.
    assert!(engine.execute_sql("SELECT REGEXP_REPLACE(s, 'a', 'b', 'i') AS v FROM t").is_err());
    Ok(())
}

#[test]
fn errors_read_as_sql_with_inline_hints() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let message = |sql: &str| engine.execute_sql(sql).err().map(|error| error.to_string()).unwrap_or_default();
    assert!(message("SELECT SUBSTRNG(s, 1, 2) AS v FROM t").ends_with("Unknown function: SUBSTRNG; did you mean SUBSTRING?"));
    assert!(message("SELECT TOTALLY_UNKNOWN(s) AS v FROM t").ends_with("Unknown function: TOTALLY_UNKNOWN"));
    let missing = message("SELECT aa FROM t");
    assert!(missing.contains("; did you mean \"a\"?") && !missing.contains('\n'), "{missing:?}");
    let ungrouped = message("SELECT a, SUM(b) FROM t");
    assert!(ungrouped.contains("select item 'a' needs a GROUP BY"), "{ungrouped}");
    Ok(())
}

#[test]
fn duplicate_output_names_name_the_column() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    for (sql, expected) in [
        ("SELECT 1 AS v, 2 AS v", "duplicate SELECT output column 'v'"),
        ("SELECT 1 + 1, 1 + 1", "duplicate SELECT output column '1 + 1'"),
        ("SELECT n AS v, n + 1 AS v FROM t", "duplicate SELECT output column 'v'"),
    ] {
        let message = engine
            .execute_sql(sql)
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        assert!(message.contains(expected), "{sql}: {message}");
    }
    let fine = engine.execute_sql("SELECT 1 AS v, 2 AS w")?;
    assert_eq!(fine.width(), 2);
    Ok(())
}

#[test]
fn literal_integer_overflow_is_refused() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    for (sql, expected) in [
        ("SELECT 9223372036854775807 + 1", "Integer addition overflow"),
        ("SELECT -9223372036854775807 - 2", "Integer subtraction overflow"),
        ("SELECT 4611686018427387904 * 2", "Integer multiplication overflow"),
        ("SELECT 2 * 4611686018427387904", "Integer multiplication overflow"),
        ("SELECT (9223372036854775807) + 1", "Integer addition overflow"),
    ] {
        let message = engine
            .execute_sql(sql)
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        assert!(message.contains(expected), "{sql}: {message}");
    }
    // In-range literal arithmetic keeps its value and narrow type.
    let ok = engine.execute_sql("SELECT 9223372036854775806 + 1 AS a")?;
    assert_eq!(ok.column("a")?.i64()?.get(0), Some(i64::MAX));
    Ok(())
}

#[test]
fn caret_is_refused_because_dialects_disagree() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let message = engine
        .execute_sql("SELECT 2 ^ 10")
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("Invalid operator"), "{message}");
    let power = engine.execute_sql("SELECT POWER(2, 10) AS v")?;
    assert_eq!(
        power.column("v")?.f64()?.get(0),
        Some(1024.0),
        "POWER is the exponentiation spelling"
    );
    Ok(())
}

#[test]
fn negative_left_right_counts_keep_all_but_that_many() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let left = engine.execute_sql("SELECT LEFT(s, -2) AS v FROM t")?;
    assert_eq!(left.column("v")?.str()?.iter().collect::<Vec<_>>(), [Some("x"), Some(""), Some("")]);
    let right = engine.execute_sql("SELECT RIGHT(s, -2) AS v FROM t")?;
    assert_eq!(right.column("v")?.str()?.iter().collect::<Vec<_>>(), [Some("y"), Some(""), Some("")]);
    let column = engine.execute_sql("SELECT RIGHT(s, a) AS v FROM t")?;
    assert_eq!(column.column("v")?.str()?.iter().collect::<Vec<_>>(), [Some("x y"), Some(""), Some("q")]);
    for (sql, expected) in [
        ("SELECT LPAD(s, -2, '*') AS v FROM t", vec![Some(""), Some(""), Some("")]),
        ("SELECT RPAD(s, a, '*') AS v FROM t", vec![Some("x y****"), Some(""), Some("q**")]),
    ] {
        let output = engine.execute_sql(sql)?;
        assert_eq!(output.column("v")?.str()?.iter().collect::<Vec<_>>(), expected, "{sql}");
    }
    let kept = engine.execute_sql("SELECT LEFT(s, 2) AS v FROM t")?;
    assert_eq!(kept.column("v")?.str()?.get(0), Some("x "));
    Ok(())
}

#[test]
fn numeric_columns_compare_with_numeric_text_literals() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let rows = |sql: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> { ints(&engine.execute_sql(sql)?, "a") };
    // The text reads as the column's number type, as in PostgreSQL and DuckDB.
    assert_eq!(rows("SELECT a FROM t WHERE a = '7'")?, [Some(7)]);
    assert_eq!(rows("SELECT a FROM t WHERE '3' = a")?, [Some(3)]);
    assert_eq!(rows("SELECT a FROM t WHERE a > ' 2 ' ORDER BY a")?, [Some(3), Some(7)]);
    let message = engine.execute_sql("SELECT a FROM t WHERE a = 'seven'").err().map(|error| error.to_string()).unwrap_or_default();
    assert!(message.contains("'seven' is not a valid number"), "{message}");
    // A literal NULL condition is unknown, never true.
    let result = engine.execute_sql("SELECT CASE WHEN NULL THEN 1 ELSE 2 END AS c FROM t")?;
    assert_eq!(ints(&result, "c")?, [Some(2), Some(2), Some(2)]);
    Ok(())
}

#[test]
fn format_numeric_specs_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE t (k INTEGER, n BIGINT, x DOUBLE);
         INSERT INTO t VALUES (1, 42, 3.14159), (2, -7, -0.5), (3, 1234567, 1234567.891), (4, 0, 0.0), (5, 255, 1e-5);",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!("k" => [1_i32, 2, 3, 4, 5], "n" => [42_i64, -7, 1_234_567, 0, 255], "x" => [3.14159_f64, -0.5, 1_234_567.891, 0.0, 1e-5])?,
    )?;
    let integer_specs = ["{}", "{:d}", "{:5d}", "{:<5d}|", "{:^7d}|", "{:05d}", "{:+d}", "{: d}", "{:,}", "{:x}", "{:X}", "{:#x}", "{:o}", "{:#b}", "{:*>10}"];
    let float_specs = ["{}", "{:.2f}", "{:08.3f}", "{:+.1f}", "{:,.2f}", "{:,}", "{:e}", "{:.2e}", "{:E}", "{:*>10}"];
    for (column, specs) in [("n", &integer_specs[..]), ("x", &float_specs[..])] {
        for spec in specs {
            let sql = format!("SELECT FORMAT('{spec}', {column}) AS v FROM t ORDER BY k");
            let mut statement = duck.prepare(&sql)?;
            let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
            let ours: Vec<Option<String>> =
                engine.execute_sql(&sql)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
            assert_eq!(ours, theirs, "{spec} {column}");
        }
    }
    Ok(())
}

#[test]
fn shifts_past_the_integer_width_are_checked_not_wrapped() -> Result<(), Box<dyn std::error::Error>> {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("n" => [7_i64, 0, -8, 1], "a" => [70_i64, 70, 2, 62])?)?;
    let values = |sql: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.column("v")?.i64()?.iter().collect())
    };
    // A right shift of 64+ bits leaves 0 or -1; 0 shifted left stays 0.
    assert_eq!(values("SELECT n >> a AS v FROM t")?, [Some(0), Some(0), Some(-2), Some(0)]);
    assert_eq!(values("SELECT n * 0 << a AS v FROM t")?, [Some(0); 4]);
    assert_eq!(values("SELECT 1 << 62 AS v FROM t")?[0], Some(1 << 62));
    for (sql, expected) in [
        ("SELECT n << a AS v FROM t", "overflow in left shift (7 << 70)"),
        ("SELECT 7 << 63 AS v FROM t", "overflow in left shift"),
        ("SELECT 1 << -1 AS v FROM t", "negative amount -1"),
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains(expected), "{sql}: {error}");
    }
    // Validation rules share the same check.
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::from([("n".to_string(), AdapterValue::Integer(7))]);
    assert_eq!(adapter.evaluate_expression("n >> 70", &row)?, AdapterValue::Integer(0));
    assert!(adapter.evaluate_expression("n << 70", &row).is_err());
    Ok(())
}

#[test]
fn integer_overflow_is_caught_on_every_arithmetic_path() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    // Null-free contiguous columns, columns with NULLs, a narrower type, and scalars.
    engine.register_table(
        "t",
        &df!(
            "big" => [1_i64, i64::MAX],
            "small" => [1_i32, 1],
            "nullable" => [None, Some(i64::MAX)],
            "low" => [0_i64, i64::MIN]
        )?,
    )?;
    for sql in [
        "SELECT big + 1 AS v FROM t",
        "SELECT 1 + big AS v FROM t",
        "SELECT big + small AS v FROM t",
        "SELECT nullable + 1 AS v FROM t",
        "SELECT low - 1 AS v FROM t",
        "SELECT big * 2 AS v FROM t",
        "SELECT low * -1 AS v FROM t",
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains("overflow"), "{sql}: {error}");
    }
    // In range: the same paths return the exact results.
    let values = |sql: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.column("v")?.i64()?.iter().collect())
    };
    assert_eq!(values("SELECT big - small AS v FROM t")?, [Some(0), Some(i64::MAX - 1)]);
    assert_eq!(values("SELECT nullable - 1 AS v FROM t")?, [None, Some(i64::MAX - 1)]);
    assert_eq!(values("SELECT low + small AS v FROM t")?, [Some(1), Some(i64::MIN + 1)]);
    Ok(())
}

#[test]
fn numeric_conditions_are_truthy_in_case_where_having() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!("x" => [Some(1_i64), Some(0), Some(2), None], "g" => ["a", "b", "a", "b"])?,
    )?;
    let count = |sql: &str| -> Result<i64, Box<dyn std::error::Error>> {
        let frame = engine.execute_sql(sql)?;
        Ok(frame.columns()[0].i64()?.get(0).unwrap_or_default())
    };
    assert_eq!(count("SELECT COUNT(*) AS c FROM t WHERE 1")?, 4);
    assert_eq!(count("SELECT COUNT(*) AS c FROM t WHERE 0")?, 0);
    assert_eq!(count("SELECT COUNT(*) AS c FROM t WHERE 2.5")?, 4);
    assert_eq!(count("SELECT COUNT(*) AS c FROM t WHERE NULL")?, 0);
    assert_eq!(count("SELECT COUNT(*) AS c FROM t WHERE x")?, 2);
    let cases = engine.execute_sql(
        "SELECT CASE WHEN 1 THEN 'y' ELSE 'n' END AS a, CASE WHEN 0 THEN 'y' ELSE 'n' END AS b, \
         CASE WHEN 2.5 THEN 'y' ELSE 'n' END AS c, CASE WHEN CAST('NaN' AS DOUBLE) THEN 'y' ELSE 'n' END AS d",
    )?;
    let text = |name: &str| -> Option<String> { cases.column(name).ok()?.str().ok()?.get(0).map(str::to_string) };
    assert_eq!(text("a").as_deref(), Some("y"));
    assert_eq!(text("b").as_deref(), Some("n"));
    assert_eq!(text("c").as_deref(), Some("y"));
    assert_eq!(text("d").as_deref(), Some("y"));
    assert_eq!(count("SELECT COUNT(*) AS c FROM (SELECT g FROM t GROUP BY g HAVING 1) s")?, 2);
    assert_eq!(count("SELECT COUNT(*) AS c FROM (SELECT g FROM t GROUP BY g HAVING 0) s")?, 0);
    assert_eq!(count("SELECT COUNT(*) AS c FROM (SELECT x FROM t QUALIFY 1) s")?, 4);
    let message = engine
        .execute_sql("SELECT COUNT(*) AS c FROM t WHERE 'true'")
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("text is not a Boolean condition"), "{message}");
    Ok(())
}

#[test]
fn text_integer_casts_round_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = engine()?;
    for sql in [
        "SELECT CAST(CAST('42.5' AS INTEGER) AS VARCHAR) AS v",
        "SELECT CAST(CAST('-42.5' AS INTEGER) AS VARCHAR) AS v",
        "SELECT CAST(CAST('1e3' AS BIGINT) AS VARCHAR) AS v",
        "SELECT CAST(CAST('1.2e1' AS BIGINT) AS VARCHAR) AS v",
        "SELECT CAST(CAST('1.4999' AS INTEGER) AS VARCHAR) AS v",
        "SELECT CAST(CAST(' 42 ' AS INTEGER) AS VARCHAR) AS v",
    ] {
        let ours = engine.execute_sql(sql)?.column("v")?.cast(&DataType::String)?.str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    assert_eq!(engine.execute_sql("SELECT CAST('x' AS INTEGER) AS v")?.column("v")?.get(0)?, AnyValue::Null);
    Ok(())
}
