use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn atan2_gcd_lcm_and_float_class_tests() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!(
        "x" => [Some(1.0_f64), Some(f64::NAN), Some(f64::INFINITY), None],
        "a" => [Some(12_i64), Some(-4), Some(0), None],
        "b" => [Some(18_i64), Some(6), Some(0), Some(1)]
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT ATAN2(1, -1) AS angle, GCD(a, b) AS g, LCM(a, b) AS l, ISNAN(x) AS nan, ISINF(x) AS inf, ISFINITE(x) AS fin FROM t",
    )?;
    let angle = result.column("angle")?.f64()?.get(0).ok_or("angle")?;
    assert!((angle - 3.0 * std::f64::consts::FRAC_PI_4).abs() < 1e-12, "{angle}");
    assert_eq!(result.column("g")?.i64()?.iter().collect::<Vec<_>>(), [Some(6), Some(2), Some(0), None]);
    assert_eq!(result.column("l")?.i64()?.iter().collect::<Vec<_>>(), [Some(36), Some(12), Some(0), None]);
    let flags = |name: &str| -> Result<Vec<Option<bool>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.bool()?.iter().collect())
    };
    assert_eq!(flags("nan")?, [Some(false), Some(true), Some(false), None]);
    assert_eq!(flags("inf")?, [Some(false), Some(false), Some(true), None]);
    assert_eq!(flags("fin")?, [Some(true), Some(false), Some(false), None]);
    let error = engine.execute_sql("SELECT LCM(9223372036854775807, 2)").expect_err("overflow");
    assert!(error.to_string().contains("outside the 64-bit integer range"), "{error}");
    Ok(())
}

#[test]
fn factorial_bit_count_width_bucket_and_round_even() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("x" => [Some(-1.0_f64), Some(0.0), Some(5.5), Some(10.0), None])?)?;
    let ints = |sql: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.columns()[0].i64()?.iter().collect())
    };
    assert_eq!(ints("SELECT FACTORIAL(5)")?, [Some(120)]);
    assert_eq!(ints("SELECT FACTORIAL(20)")?, [Some(2_432_902_008_176_640_000)]);
    assert_eq!(ints("SELECT BIT_COUNT(255)")?, [Some(8)]);
    // Four buckets over [0, 10): below, first, third, at the upper bound, NULL.
    assert_eq!(ints("SELECT WIDTH_BUCKET(x, 0, 10, 4) FROM t")?, [Some(0), Some(1), Some(3), Some(5), None]);
    let rounded = engine.execute_sql("SELECT ROUND_EVEN(2.5) AS a, ROUND_EVEN(3.5) AS b, ROUND_EVEN(0.125, 2) AS c")?;
    for (name, expected) in [("a", 2.0), ("b", 4.0), ("c", 0.12)] {
        let value = rounded.column(name)?.f64()?.get(0).ok_or("value")?;
        assert!((value - expected).abs() < 1e-12, "{name}: {value}");
    }
    let error = engine.execute_sql("SELECT FACTORIAL(21)").expect_err("too large");
    assert!(error.to_string().contains("needs 0 through 20"), "{error}");
    Ok(())
}

#[test]
fn width_bucket_refuses_unrepresentable_overflow_bucket() -> Result<(), Box<dyn std::error::Error>> {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    for expression in [
        "WIDTH_BUCKET(10, 0, 10, 9223372036854775807)",
        "WIDTH_BUCKET(0, 10, 0, 9223372036854775807)",
    ] {
        let error = engine.execute_sql(&format!("SELECT {expression}")).expect_err("overflow bucket");
        assert!(error.to_string().contains("WIDTH_BUCKET result exceeds the BIGINT range"), "{error}");
        let error = adapter.evaluate_expression(expression, &row).expect_err("rule overflow bucket");
        assert!(error.to_string().contains("WIDTH_BUCKET result exceeds the BIGINT range"), "{error}");
    }
    for (expression, expected) in [
        ("WIDTH_BUCKET(10, 0, 10, 9223372036854775806)", i64::MAX),
        ("WIDTH_BUCKET(-1, 0, 10, 9223372036854775807)", 0),
        ("WIDTH_BUCKET(0, 0, 10, 9223372036854775807)", 1),
    ] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v"))?;
        assert_eq!(result.column("v")?.i64()?.get(0), Some(expected), "{expression}");
        assert_eq!(adapter.evaluate_expression(expression, &row)?, AdapterValue::Integer(expected));
    }
    Ok(())
}

#[test]
fn width_bucket_rejects_nan_but_classifies_infinities() -> Result<(), Box<dyn std::error::Error>> {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    for bounds in ["0, 10", "10, 0"] {
        let expression = format!("WIDTH_BUCKET(CAST('NaN' AS DOUBLE), {bounds}, 4)");
        let error = engine.execute_sql(&format!("SELECT {expression}")).expect_err("NaN operand");
        assert!(error.to_string().contains("WIDTH_BUCKET operand must not be NaN"), "{error}");
        let error = adapter.evaluate_expression(&expression, &row).expect_err("rule NaN operand");
        assert!(error.to_string().contains("WIDTH_BUCKET operand must not be NaN"), "{error}");
    }
    for (operand, bounds, expected) in [
        ("Infinity", "0, 10", 5), ("-Infinity", "0, 10", 0),
        ("Infinity", "10, 0", 0), ("-Infinity", "10, 0", 5),
    ] {
        let expression = format!("WIDTH_BUCKET(CAST('{operand}' AS DOUBLE), {bounds}, 4)");
        let result = engine.execute_sql(&format!("SELECT {expression} AS v"))?;
        assert_eq!(result.column("v")?.i64()?.get(0), Some(expected));
        assert_eq!(adapter.evaluate_expression(&expression, &row)?, AdapterValue::Integer(expected));
    }
    Ok(())
}

#[test]
fn width_bucket_handles_overflowing_finite_spans() -> Result<(), Box<dyn std::error::Error>> {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    for (operand, ascending, descending) in [
        ("-7.5e307", 1, 4), ("-2.5e307", 2, 3),
        ("2.5e307", 3, 2), ("7.5e307", 4, 1),
    ] {
        for (bounds, expected) in [("-1e308, 1e308", ascending), ("1e308, -1e308", descending)] {
            let expression = format!("WIDTH_BUCKET({operand}, {bounds}, 4)");
            let result = engine.execute_sql(&format!("SELECT {expression} AS v"))?;
            assert_eq!(result.column("v")?.i64()?.get(0), Some(expected), "{expression}");
            assert_eq!(adapter.evaluate_expression(&expression, &row)?, AdapterValue::Integer(expected), "{expression}");
        }
    }
    Ok(())
}

#[test]
fn width_bucket_preserves_large_integer_counts() -> Result<(), Box<dyn std::error::Error>> {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    for (operand, count, expected) in [
        ("0.5", 9_007_199_254_740_995_i64, 4_503_599_627_370_498_i64),
        ("0.3", 10, 4),
        ("0.5", i64::MAX, 4_611_686_018_427_387_904),
        ("0.25", i64::MAX, 2_305_843_009_213_693_952),
        ("0.75", i64::MAX, 6_917_529_027_641_081_856),
    ] {
        let expression = format!("WIDTH_BUCKET({operand}, 0, 1, {count})");
        let result = engine.execute_sql(&format!("SELECT {expression} AS v"))?;
        assert_eq!(result.column("v")?.i64()?.get(0), Some(expected), "{expression}");
        assert_eq!(adapter.evaluate_expression(&expression, &row)?, AdapterValue::Integer(expected), "{expression}");
    }
    Ok(())
}

#[test]
fn integer_cast_rounds_long_fractions_without_intermediate_overflow() -> Result<(), Box<dyn std::error::Error>> {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    let engine = seaglass_sql::engine::create_engine();
    for (text, expected) in [
        ("0.99999999999999999999999999999999999999", 1),
        ("-0.99999999999999999999999999999999999999", -1),
        ("0.50000000000000000000000000000000000000", 1),
        ("-0.50000000000000000000000000000000000000", -1),
        ("0.49999999999999999999999999999999999999", 0),
        ("-0.49999999999999999999999999999999999999", 0),
        ("9223372036854775807.0", i64::MAX),
        ("-9223372036854775808.0", i64::MIN),
        ("0e1000", 0),
        ("-0.000e2147483647", 0),
        ("0e-2147483648", 0),
        ("1e-2147483648", 0),
        ("-1e-2147483648", 0),
        ("1.1e-2147483648", 0),
        ("1.00000000000000000000000000000000000000000000000000", 1),
        ("-1.50000000000000000000000000000000000000000000000000", -2),
        ("9223372036854775807.00000000000000000000000000000000000000", i64::MAX),
        ("1.00000000000000000000000000000000000000000000000000e2", 100),
        ("1.23456789123456789123456789123456789123456789123456789123456789", 1),
        ("0.99999999999999999999999999999999999999999999999999999999999999", 1),
        ("-0.49999999999999999999999999999999999999999999999999999999999999", 0),
        ("1.23456789123456789123456789123456789123456789123456789123456789e2", 123),
    ] {
        let result = engine.execute_sql(&format!("SELECT CAST('{text}' AS BIGINT) AS v"))?;
        assert_eq!(result.column("v")?.i64()?.get(0), Some(expected), "{text}");
        assert_eq!(adapter.evaluate_expression(&format!("CAST('{text}' AS BIGINT)"), &row)?, AdapterValue::Integer(expected), "{text}");
    }
    Ok(())
}

#[test]
fn gcd_and_lcm_long_name_aliases_agree() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql(
        "SELECT GREATEST_COMMON_DIVISOR(12, 18) AS g, LEAST_COMMON_MULTIPLE(4, 6) AS l, GREATEST_COMMON_DIVISOR(-12, 18) AS ng, LEAST_COMMON_MULTIPLE(0, 5) AS z",
    )?;
    assert_eq!(result.column("g")?.i64()?.get(0), Some(6));
    assert_eq!(result.column("l")?.i64()?.get(0), Some(12));
    assert_eq!(result.column("ng")?.i64()?.get(0), Some(6));
    assert_eq!(result.column("z")?.i64()?.get(0), Some(0));
    Ok(())
}

#[test]
fn signbit_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql(
        "SELECT SIGNBIT(-0.0) AS a, SIGNBIT(0.0) AS b, SIGNBIT(-2.5) AS c, SIGNBIT(CAST('NaN' AS DOUBLE)) AS d, SIGNBIT(CAST('-NaN' AS DOUBLE)) AS e, SIGNBIT(NULL) AS f",
    )?;
    let mut values = Vec::new();
    for name in ["a", "b", "c", "d", "e", "f"] {
        values.push(result.column(name)?.bool()?.get(0));
    }
    assert_eq!(values, [Some(false), Some(false), Some(true), Some(false), Some(true), None]);
    Ok(())
}

#[test]
fn named_arithmetic_functions_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT ADD(2,3) AS a",
        "SELECT SUBTRACT(2,3) AS a",
        "SELECT MULTIPLY(2,3) AS a",
        "SELECT ADD(1.5,2) AS a",
        "SELECT ADD(NULL,3) AS a",
        "SELECT DIVIDE(7,2) AS a",
        "SELECT DIVIDE(-7,2) AS a",
        "SELECT DIVIDE(7,-2) AS a",
        "SELECT DIVIDE(7,0) AS a",
        "SELECT DIVIDE(1.5,0.5) AS a",
        "SELECT DIVIDE(NULL,2) AS a",
        "SELECT XOR(5,3) AS a",
        "SELECT XOR(-1,1) AS a",
        "SELECT XOR(NULL,3) AS a",
        "SELECT ADD(DATE '2024-01-01', 1) AS a",
    ] {
        let cast = format!("SELECT CAST((SELECT a FROM ({sql})) AS VARCHAR) AS a");
        let column = engine.execute_sql(&cast)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&cast, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn gamma_and_lgamma_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (expression, expected) in [("GAMMA(0.5)", 1.772453850905516_f64), ("GAMMA(5)", 24.0), ("GAMMA(-0.5)", -3.5449077018110318), ("GAMMA(1.5)", 0.886226925452758), ("LGAMMA(5)", 3.1780538303479458)] {
        let sql = format!("SELECT CAST({expression} AS DOUBLE) AS a");
        let ours = engine.execute_sql(&sql)?.column("a")?.f64()?.get(0).ok_or("missing gamma value")?;
        assert!((ours - expected).abs() <= expected.abs() * 1e-15, "{expression}: {ours} vs {expected}");
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<f64>>(0))?.ok_or("missing duck value")?;
        assert!((ours - theirs).abs() <= theirs.abs() * 1e-15, "{expression}: {ours} vs {theirs}");
    }
    let nan = engine.execute_sql("SELECT GAMMA(-1) AS a")?.column("a")?.f64()?.get(0).ok_or("missing gamma")?;
    assert!(nan.is_nan());
    let inf = engine.execute_sql("SELECT LGAMMA(-1) AS a")?.column("a")?.f64()?.get(0).ok_or("missing lgamma")?;
    assert!(inf.is_infinite() && inf > 0.0);
    for (sql, expected) in [
        ("SELECT GAMMA(0) AS a", "cannot take gamma of zero"),
        ("SELECT LGAMMA(0) AS a", "cannot take log gamma of zero"),
    ] {
        let message = engine.execute_sql(sql).err().map(|error| error.to_string()).unwrap_or_default();
        assert!(message.contains(expected), "{message}");
    }
    Ok(())
}
