//! DuckDB-named date functions checked against DuckDB itself.
use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

const DATES: [&str; 10] = [
    "2024-01-01", "2023-01-01", "2021-01-03", "2020-12-31", "2024-02-29",
    "2019-12-30", "2026-06-15", "2000-03-05", "1999-12-31", "2027-01-01",
];

fn compare(expressions: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (d DATE)")?;
    for date in DATES {
        duck.execute(&format!("INSERT INTO t VALUES (DATE '{date}')"), [])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    let parsed = DATES
        .iter()
        .map(|date| chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d"))
        .collect::<Result<Vec<_>, _>>()?;
    engine.register_table("t", &df!("d" => parsed)?)?;
    for expression in expressions {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v FROM t");
        let mut statement = duck.prepare(&sql)?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
        let ours: Vec<Option<String>> =
            engine.execute_sql(&sql)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn date_diff_counts_boundaries_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let mut expressions = Vec::new();
    for unit in ["day", "hour", "minute", "second", "week", "weeks", "month", "quarter", "year"] {
        // Dates, and timestamps whose time of day crosses a boundary (23:30 -> 01:15).
        expressions.push(format!("DATE_DIFF('{unit}', DATE '2020-01-01', d)"));
        expressions.push(format!(
            "DATE_DIFF('{unit}', CAST(d AS TIMESTAMP) + INTERVAL 23 HOUR + INTERVAL 30 MINUTE, TIMESTAMP '2022-03-03 01:15:30')"
        ));
    }
    compare(&expressions)
}

#[test]
fn yearweek_is_iso_year_and_week_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    compare(&["YEARWEEK(d)".to_string()])
}

#[test]
fn negative_round_and_trunc_precision_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let numbers: [Option<i64>; 7] = [Some(25), Some(-25), Some(1234), Some(-1251), Some(0), None, Some(99)];
    let floats: [Option<f64>; 7] = [Some(25.0), Some(-25.0), Some(1234.5), Some(-1251.0), Some(0.4), None, Some(99.9)];
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (k INTEGER, n BIGINT, x DOUBLE)")?;
    for (index, (number, float)) in numbers.iter().zip(&floats).enumerate() {
        duck.execute("INSERT INTO t VALUES (?, ?, ?)", duckdb::params![i32::try_from(index)?, number, float])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("k" => (0..7).collect::<Vec<i32>>(), "n" => numbers, "x" => floats)?)?;
    for expression in ["ROUND(n, -1)", "ROUND(n, -2)", "ROUND(x, -1)", "ROUND(x, -2)", "TRUNC(x, -1)", "TRUNC(x, -2)"] {
        let sql = format!("SELECT CAST({expression} AS DOUBLE) AS v FROM t ORDER BY k");
        let mut statement = duck.prepare(&sql)?;
        let theirs: Vec<Option<f64>> = statement.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
        let ours: Vec<Option<f64>> = engine.execute_sql(&sql)?.column("v")?.f64()?.iter().collect();
        assert_eq!(ours, theirs, "{expression}");
    }
    // Integers stay integers.
    assert!(engine.execute_sql("SELECT ROUND(n, -1) AS v FROM t")?.column("v")?.dtype().is_integer());
    Ok(())
}

#[test]
fn text_casts_to_date_and_decimal_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let texts = ["2024-02-29", "2024-02-29 13:45:00", "2024-02-29T13:45:00.123", " 7 ", "-3.25", "2024-02-30 10:00:00"];
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (k INTEGER, s VARCHAR)")?;
    for (key, text) in texts.iter().enumerate() {
        duck.execute("INSERT INTO t VALUES (?, ?)", duckdb::params![i32::try_from(key)?, text])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("k" => (0..6).collect::<Vec<i32>>(), "s" => texts)?)?;
    // A complete ISO timestamp casts to its date; text keeps the NULL-on-failure rule.
    for target in ["DATE", "DECIMAL(10,2)"] {
        let sql = format!("SELECT CAST(TRY_CAST(s AS {target}) AS VARCHAR) AS v FROM t ORDER BY k");
        let mut statement = duck.prepare(&sql)?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
        let ours: Vec<Option<String>> =
            engine.execute_sql(&sql)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{target}");
    }
    Ok(())
}

#[test]
fn strftime_last_day_and_epoch_ms_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("one", &df!("k" => [1_i32])?)?;
    let moment = "CAST('2024-03-05 07:08:09.123456' AS TIMESTAMP)";
    for expression in [
        // `%f` is six digits of microseconds, as in C, Python, and DuckDB.
        format!("STRFTIME({moment}, '%f')"),
        format!("STRFTIME({moment}, '%H:%M:%S.%f')"),
        format!("STRFTIME({moment}, '%Y-%m-%d %%f')"),
        format!("STRFTIME({moment}, '%c')"),
        format!("STRFTIME({moment}, '%x')"),
        format!("STRFTIME({moment}, '%n')"),
        // LAST_DAY is a DATE.
        format!("LAST_DAY({moment})"),
        "LAST_DAY(DATE '2024-02-10')".to_string(),
        format!("EPOCH_MS({moment})"),
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v FROM one");
        let theirs: Option<String> = duck.query_row(&format!("SELECT CAST({expression} AS VARCHAR) AS v"), [], |row| row.get(0))?;
        let ours = engine.execute_sql(&sql)?.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn date_differences_are_whole_days_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE t AS SELECT * FROM (VALUES (0, DATE '2024-02-29', DATE '2024-01-01'), (1, DATE '1999-12-31', DATE '2000-03-01'), (2, NULL, DATE '2024-01-01')) v(k, d, e)",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    let date = |name: &str, values: [Option<&str>; 3]| Series::new(name.into(), values).cast(&DataType::Date);
    engine.register_table(
        "t",
        &DataFrame::new(
            3,
            vec![
                Series::new("k".into(), [0_i32, 1, 2]).into(),
                date("d", [Some("2024-02-29"), Some("1999-12-31"), None])?.into(),
                date("e", [Some("2024-01-01"), Some("2000-03-01"), Some("2024-01-01")])?.into(),
            ],
        )?,
    )?;
    for expression in ["d - e", "e - d", "d - DATE '2000-01-01'", "(d - e) * 2", "TYPEOF(d - e)", "d - e > 30", "k - k"] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v FROM t ORDER BY k");
        let mut statement = duck.prepare(&sql)?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
        let ours: Vec<Option<String>> =
            engine.execute_sql(&sql)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{expression}");
    }
    // Validation rules: the same day count, and `date +/- n` shifts by days.
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::from([
        ("d".to_string(), AdapterValue::Date("2024-02-29".into())),
        ("e".to_string(), AdapterValue::Date("2024-01-01".into())),
    ]);
    for (expression, expected) in [
        ("d - e", AdapterValue::Integer(59)),
        ("d - e > 30", AdapterValue::Boolean(true)),
        ("CAST(d + 1 AS VARCHAR)", AdapterValue::String("2024-03-01".into())),
        ("CAST(d - 60 AS VARCHAR)", AdapterValue::String("2023-12-31".into())),
    ] {
        assert_eq!(adapter.evaluate_expression(expression, &row)?, expected, "{expression}");
    }
    Ok(())
}

#[test]
fn multi_year_truncation_aligns_to_year_zero_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let dates = ["2024-02-29", "2000-12-31", "2001-01-01", "1999-06-15", "1900-12-31", "1969-12-31", "2100-05-05"];
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (k INTEGER, d DATE)")?;
    for (key, date) in dates.iter().enumerate() {
        duck.execute("INSERT INTO t VALUES (?, CAST(? AS DATE))", duckdb::params![i32::try_from(key)?, date])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &DataFrame::new(
            dates.len(),
            vec![
                Series::new("k".into(), (0..7).collect::<Vec<i32>>()).into(),
                Series::new("d".into(), dates).cast(&DataType::Date)?.into(),
            ],
        )?,
    )?;
    for expression in [
        "CAST(DATE_TRUNC('decade', d) AS DATE)",
        "CAST(DATE_TRUNC('century', d) AS DATE)",
        "CAST(DATE_TRUNC('millennium', d) AS DATE)",
        "CAST(DATE_TRUNC('century', CAST(d AS TIMESTAMP)) AS DATE)",
        "MILLENNIUM(d)",
        "CENTURY(d)",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v FROM t ORDER BY k");
        let mut statement = duck.prepare(&sql)?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
        let ours: Vec<Option<String>> =
            engine.execute_sql(&sql)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn subsecond_extractions_include_seconds_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    compare(&[
        "MILLISECOND(TIMESTAMP '2024-05-15 10:30:09.123456')".to_string(),
        "MICROSECOND(TIMESTAMP '2024-05-15 10:30:09.123456')".to_string(),
        "EXTRACT(MILLISECOND FROM TIMESTAMP '2024-05-15 10:30:09.123456')".to_string(),
        "EXTRACT(MICROSECOND FROM TIMESTAMP '2024-05-15 10:30:09.123456')".to_string(),
        "DATE_PART('weekofyear', d)".to_string(),
    ])
}

#[test]
fn date_trunc_short_units_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let stamp = "TIMESTAMP '2024-03-05 14:07:09.123456'";
    compare(&[
        format!("CAST(DATE_TRUNC('yr', {stamp}) AS DATE)"),
        format!("CAST(DATE_TRUNC('mon', {stamp}) AS DATE)"),
        format!("CAST(DATE_TRUNC('dayofmonth', {stamp}) AS DATE)"),
        format!("CAST(DATE_TRUNC('hr', {stamp}) AS DATE)"),
        format!("CAST(DATE_TRUNC('min', {stamp}) AS DATE)"),
        format!("CAST(DATE_TRUNC('sec', {stamp}) AS DATE)"),
        format!("CAST(DATE_TRUNC('msec', {stamp}) AS DATE)"),
        format!("CAST(DATE_TRUNC('usec', {stamp}) AS DATE)"),
    ])
}

#[test]
fn make_timestamp_overloads_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    compare(&[
        "CAST(MAKE_TIMESTAMP(1709596800123456) AS VARCHAR)".to_string(),
        "CAST(MAKE_TIMESTAMP(2024, 3, 5, 10, 20, 30) AS DATE)".to_string(),
    ])
}

#[test]
fn date_part_one_letter_units_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let stamp = "TIMESTAMP '2024-03-05 14:07:09'";
    compare(&[
        format!("DATE_PART('d', {stamp})"),
        format!("DATE_PART('w', {stamp})"),
        format!("DATE_PART('m', {stamp})"),
        format!("DATE_PART('y', {stamp})"),
        format!("DATE_PART('h', {stamp})"),
        format!("DATE_PART('s', {stamp})"),
        format!("DATE_PART('ms', {stamp})"),
        format!("DATE_PART('us', {stamp})"),
        format!("DATE_TRUNC('d', {stamp}) = DATE_TRUNC('day', {stamp})"),
        format!("DATE_TRUNC('w', {stamp}) = DATE_TRUNC('week', {stamp})"),
        format!("DATE_TRUNC('m', {stamp}) = DATE_TRUNC('minute', {stamp})"),
        format!("DATE_TRUNC('y', {stamp}) = DATE_TRUNC('year', {stamp})"),
        format!("DATE_TRUNC('h', {stamp}) = DATE_TRUNC('hour', {stamp})"),
        format!("DATE_TRUNC('s', {stamp}) = DATE_TRUNC('second', {stamp})"),
        format!("DATE_PART('microsecond', DATE_TRUNC('ms', {stamp}))"),
        format!("DATE_PART('microsecond', DATE_TRUNC('us', {stamp}))"),
    ])
}

#[test]
fn date_diff_short_units_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let start = "TIMESTAMP '2024-03-05 00:00:00'";
    let end = "TIMESTAMP '2024-03-05 00:00:01'";
    compare(&[
        format!("DATE_DIFF('ms', {start}, {end})"),
        format!("DATE_DIFF('msec', {start}, {end})"),
        format!("DATE_DIFF('us', {start}, {end})"),
        format!("DATE_DIFF('usec', {start}, {end})"),
        format!("DATE_DIFF('sec', {start}, {end})"),
        format!("DATE_DIFF('min', {start}, {end})"),
        format!("DATE_DIFF('hr', {start}, {end})"),
        format!("DATE_DIFF('yr', {start}, {end})"),
        format!("DATE_DIFF('mon', {start}, {end})"),
        format!("DATE_DIFF('d', {start}, {end})"),
        format!("DATE_DIFF('w', {start}, {end})"),
        format!("DATE_DIFF('h', {start}, {end})"),
        format!("DATE_DIFF('s', {start}, {end})"),
        format!("DATE_DIFF('m', {start}, {end})"),
        format!("DATE_DIFF('y', {start}, {end})"),
    ])
}

#[test]
fn date_part_short_units_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let stamp = "TIMESTAMP '2024-03-05 14:07:09.123456'";
    compare(&[
        format!("DATE_PART('yr', {stamp})"),
        format!("DATE_PART('mon', {stamp})"),
        format!("DATE_PART('dayofmonth', {stamp})"),
        format!("DATE_PART('hr', {stamp})"),
        format!("DATE_PART('min', {stamp})"),
        format!("DATE_PART('sec', {stamp})"),
        format!("DATE_PART('msec', {stamp})"),
        format!("DATE_PART('usec', {stamp})"),
    ])
}

#[test]
fn date_trunc_alias_units_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    compare(&[
        "CAST(DATE_TRUNC('weekofyear', TIMESTAMP '2024-03-05 14:07:09') AS DATE)".to_string(),
        "CAST(DATE_TRUNC('dayofweek', TIMESTAMP '2024-03-05 14:07:09') AS DATE)".to_string(),
        "CAST(DATE_TRUNC('dow', TIMESTAMP '2024-03-05 14:07:09') AS DATE)".to_string(),
        "CAST(DATE_TRUNC('isodow', TIMESTAMP '2024-03-05 14:07:09') AS DATE)".to_string(),
        "CAST(DATE_TRUNC('weekday', TIMESTAMP '2024-03-05 14:07:09') AS DATE)".to_string(),
    ])
}

#[test]
fn nanosecond_extract_is_refused_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT EXTRACT(NANOSECOND FROM TIMESTAMP '2024-05-15 10:30:09.123456')",
        "SELECT DATE_PART('nanosecond', TIMESTAMP '2024-05-15 10:30:09.123456')",
        "SELECT DATE_TRUNC('nanosecond', TIMESTAMP '2024-05-15 10:30:09.123456')",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql} should be refused");
    }
    let result = engine.execute_sql("SELECT NANOSECOND(TIMESTAMP '2024-05-15 10:30:09.123456') AS v")?;
    assert_eq!(
        result.column("v")?.get(0)?.try_extract::<i64>()?,
        9_123_456_000,
        "direct NANOSECOND keeps working"
    );
    Ok(())
}

#[test]
fn extract_century_decade_and_millennium_match_duckdb(
) -> Result<(), Box<dyn std::error::Error>> {
    compare(&[
        "EXTRACT(CENTURY FROM d)".to_string(),
        "EXTRACT(DECADE FROM d)".to_string(),
        "EXTRACT(MILLENNIUM FROM d)".to_string(),
        "DATE_PART('millennium', d)".to_string(),
        "DATE_PART('decade', d)".to_string(),
    ])
}

#[test]
fn parse_failures_report_one_line_without_polars_advice(
) -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let message = engine
        .execute_sql("SELECT STRPTIME('2024-13-01', '%Y-%m-%d')")
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("2024-13-01"), "{message}");
    assert!(!message.contains("You might want to try"), "{message}");
    for (sql, expected) in [
        ("SELECT MAKE_DATE(2024, 2, 30)", "2024-02-30"),
        ("SELECT MAKE_TIMESTAMP(2024, 13, 1, 0, 0, 0)", "2024-13-01 00:00:00"),
    ] {
        let message = engine
            .execute_sql(sql)
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        assert!(message.contains(expected), "{sql}: {message}");
        assert!(!message.contains("could not find an appropriate format"), "{sql}: {message}");
        assert_eq!(message.lines().count(), 1, "{sql}: {message}");
    }
    Ok(())
}

#[test]
fn epoch_units_julian_and_make_timestamp_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "EPOCH_US(DATE '2024-01-01')",
        "EPOCH_NS(TIMESTAMP '1969-12-31 23:59:59')",
        "JULIAN(DATE '2024-01-01')",
        "JULIAN(TIMESTAMP '2024-01-01 12:00:00')",
        "JULIAN(DATE '1969-12-31')",
        "EPOCH_US(MAKE_TIMESTAMP_MS(1700000000123))",
        "EPOCH_US(MAKE_TIMESTAMP_MS(-1000))",
        "EPOCH_NS(MAKE_TIMESTAMP_NS(-1000000000))",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn try_strptime_and_datesub_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT CAST(EPOCH_MS(TRY_STRPTIME('2024-01-02', '%Y-%m-%d')) AS VARCHAR) AS a",
        "SELECT CAST(EPOCH_MS(TRY_STRPTIME('bad', '%Y-%m-%d')) AS VARCHAR) AS a",
        "SELECT CAST(EPOCH_MS(TRY_STRPTIME(NULL, '%Y-%m-%d')) AS VARCHAR) AS a",
        "SELECT CAST(DATESUB('day', DATE '2024-01-10', DATE '2024-01-01') AS VARCHAR) AS a",
        "SELECT CAST(DATESUB('month', DATE '2024-03-01', DATE '2024-01-01') AS VARCHAR) AS a",
    ] {
        let column = engine.execute_sql(sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn era_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "ERA(DATE '2024-01-01')",
        "ERA(DATE '0001-01-01')",
        "ERA(DATE '0000-01-01')",
        "ERA(TIMESTAMP '1969-12-31 23:00:00')",
    ] {
        let sql = format!("SELECT CAST(({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn timestamp_casts_ignore_timezone_suffixes_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for text in [
        "2024-01-01T12:34:56Z",
        "2024-01-01 12:34:56+02:00",
        "2024-01-01T12:34:56-05:30",
        "2024-01-01 12:34:56",
        " 2024-01-01 12:34:56 ",
        "2024-01-01T12:34:56.123456Z",
    ] {
        let sql = format!("SELECT CAST(EPOCH_MS(CAST('{text}' AS TIMESTAMP)) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn unicode_temporal_cast_inputs_return_errors_instead_of_panicking() -> Result<(), Box<dyn std::error::Error>> {
    use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
    let engine = seaglass_sql::engine::create_engine();
    let adapter = ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    for text in ["2024-01-01 12:34:56é", "2024-01-01T12:34:56😊", "12:34:56é", "12:34:56+ééx"] {
        for target in ["TIMESTAMP", "TIME"] {
            let expression = format!("CAST('{text}' AS {target})");
            assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "native: {expression}");
            assert!(adapter.evaluate_expression(&expression, &row).is_err(), "rule: {expression}");
            let expression = format!("TRY_CAST('{text}' AS {target})");
            let native = engine.execute_sql(&format!("SELECT {expression} AS v"))?;
            assert_eq!(native.column("v")?.null_count(), 1, "{expression}");
            assert_eq!(adapter.evaluate_expression(&expression, &row)?, AdapterValue::Null, "{expression}");
        }
    }
    Ok(())
}

#[test]
fn date_and_time_casts_accept_timestamp_zones_and_parts() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "CAST('2024-01-01T12:00:00Z' AS DATE)",
        "CAST('2024-01-01 12:00:00+02:00' AS DATE)",
        "CAST('2024-01-01' AS TIME)",
        "CAST('2024-01-01 12:34:56' AS TIME)",
        "CAST('2024-01-01T12:34:56Z' AS TIME)",
        "CAST('2024-01-01 12:34:56+02:00' AS TIME)",
        "CAST('2024-01-01 12:34' AS TIME)",
        "CAST('12:34:56' AS TIME)",
        "CAST('12:34:56+02:00' AS TIME)",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn time_bucket_matches_duckdb_origins() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (width, input) in [
        ("INTERVAL 15 MINUTE", "TIMESTAMP '2024-01-01 12:07:00'"),
        ("INTERVAL 1 HOUR", "TIMESTAMP '2024-01-01 12:07:00'"),
        ("INTERVAL 2 DAY", "TIMESTAMP '2024-01-01 12:07:00'"),
        ("INTERVAL 5 DAY", "TIMESTAMP '2024-01-01 12:07:00'"),
        ("INTERVAL 1 WEEK", "TIMESTAMP '2024-01-01 12:07:00'"),
        ("INTERVAL 1 MONTH", "TIMESTAMP '2024-01-01 12:07:00'"),
        ("INTERVAL 3 MONTH", "TIMESTAMP '2024-01-01 12:07:00'"),
        ("INTERVAL 1 YEAR", "TIMESTAMP '2024-01-01 12:07:00'"),
        ("INTERVAL 7 DAY", "TIMESTAMP '1969-12-31 12:07:00'"),
        ("INTERVAL 5 DAY", "TIMESTAMP '1969-12-31 12:07:00'"),
        ("INTERVAL 1 MONTH", "DATE '2024-01-19'"),
        ("INTERVAL 1 DAY", "DATE '2024-01-01'"),
        ("INTERVAL 1 HOUR", "DATE '2024-01-01'"),
    ] {
        let sql = if input.starts_with("DATE") {
            format!("SELECT CAST(TIME_BUCKET({width}, {input}) AS VARCHAR) AS a")
        } else {
            format!("SELECT CAST(EPOCH_MS(TIME_BUCKET({width}, {input})) AS VARCHAR) AS a")
        };
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for (width, input, origin) in [
        ("INTERVAL 1 DAY", "TIMESTAMP '2024-01-01 12:07:00'", "TIMESTAMP '2024-01-01 03:00:00'"),
        ("INTERVAL 1 HOUR", "TIMESTAMP '2024-01-01 12:07:00'", "TIMESTAMP '2024-01-01 00:30:00'"),
        ("INTERVAL 1 DAY", "TIMESTAMP '2024-01-01 12:07:00'", "DATE '2024-01-01'"),
        ("INTERVAL 1 MONTH", "DATE '2024-03-19'", "DATE '2024-02-15'"),
        ("INTERVAL 1 DAY", "TIMESTAMP '2024-01-01 12:07:00'", "NULL"),
    ] {
        let sql = format!("SELECT CAST(EPOCH_MS(TIME_BUCKET({width}, {input}, {origin})) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for sql in [
        "SELECT TIME_BUCKET(INTERVAL 1 HOUR, TIME '12:34:56') AS a",
        "SELECT TIME_BUCKET(INTERVAL 0 SECOND, TIMESTAMP '2024-01-01') AS a",
        "SELECT TIME_BUCKET(INTERVAL 1 MONTH + INTERVAL 1 DAY, TIMESTAMP '2024-01-01') AS a",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn strftime_timezone_tokens_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "STRFTIME(TIMESTAMP '2024-03-05 07:30:15', '%Y-%m-%d %H:%M:%S%z')",
        "STRFTIME(TIMESTAMP '2024-03-05 07:30:15', '[%Z]')",
        "STRFTIME(TIMESTAMP '2024-03-05 07:30:15', '%%z %%Z')",
        "STRFTIME(DATE '2024-03-05', '%z')",
    ] {
        let sql = format!("SELECT CAST(({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn make_time_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let expressions = ["MAKE_TIME(0,0,0)", "MAKE_TIME(12,34,56.789)", "MAKE_TIME(23,59,59.999999)"];
    for expression in expressions {
        let expected: String = duck.query_row(&format!("SELECT CAST({expression} AS VARCHAR)"), [], |row| row.get(0))?;
        let engine = seaglass_sql::engine::create_engine();
        let result = engine.execute_sql(&format!("SELECT CAST({expression} AS VARCHAR) AS t"))?;
        assert_eq!(result.column("t")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    Ok(())
}

#[test]
fn make_timestamp_accepts_fractional_seconds() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "MAKE_TIMESTAMP(2024,1,2,3,4,5.678)",
        "MAKE_TIMESTAMP(2024,1,2,24,0,0)",
        "MAKE_TIMESTAMP(2024,1,2,1,0,60)",
        "MAKE_TIMESTAMP(2024,1,2,1,0,60.5)",
        "MAKE_TIMESTAMP(2024,1,2,1,59,60)",
        "MAKE_TIMESTAMP(2024,1,2,23,59,60)",
    ] {
        let expected: String = duck.query_row(&format!("SELECT STRFTIME({expression}, '%Y-%m-%d %H:%M:%S.%f')"), [], |row| row.get(0))?;
        let result = engine.execute_sql(&format!("SELECT STRFTIME({expression}, '%Y-%m-%d %H:%M:%S.%f') AS t"))?;
        assert_eq!(result.column("t")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    assert!(engine.execute_sql("SELECT MAKE_TIMESTAMP(2024,1,2,24,1,0) AS t").is_err());
    assert!(engine.execute_sql("SELECT MAKE_TIMESTAMP(2024,1,2,1,0,61) AS t").is_err());
    Ok(())
}

#[test]
fn strptime_accepts_duckdb_date_format_specifiers() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (text, format, output) in [
        ("2024-03-05", "%x", "%Y-%m-%d %H:%M:%S.%f"),
        ("2024-03-05 07:08:09", "%c", "%Y-%m-%d %H:%M:%S.%f"),
        // STRPTIME returns millisecond precision, so use a millisecond-aligned
        // nanosecond value for `%n`.
        ("123000000", "%n", "%Y-%m-%d %H:%M:%S.%f"),
        ("2024-10", "%Y-%W", "%Y-%m-%d"),
        ("2024-10", "%Y-%U", "%Y-%m-%d"),
        ("2024-10", "%G-%V", "%Y-%m-%d"),
        ("03-05", "%m-%d", "%Y-%m-%d %H:%M:%S"),
        ("2024-03-05 07", "%Y-%m-%d %H", "%Y-%m-%d %H:%M:%S"),
        ("07 PM", "%I %p", "%Y-%m-%d %H:%M:%S"),
        ("07PM", "%I%p", "%Y-%m-%d %H:%M:%S"),
        ("07", "%M", "%Y-%m-%d %H:%M:%S"),
        ("09", "%S", "%Y-%m-%d %H:%M:%S"),
        ("07:09", "%M:%S", "%Y-%m-%d %H:%M:%S"),
    ] {
        let sql = format!("SELECT STRFTIME(STRPTIME('{text}', '{format}'), '{output}') AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{format}");
    }
    Ok(())
}

#[test]
fn strptime_accepts_short_fraction_digits() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let sql = "SELECT CAST(STRPTIME('2024-03-05 07:08:09.123', '%Y-%m-%d %H:%M:%S.%f') AS VARCHAR) AS v";
    let expected: String = duck.query_row(sql, [], |row| row.get(0))?;
    let result = engine.execute_sql(sql)?;
    assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()));
    Ok(())
}

#[test]
fn strptime_time_only_formats_default_to_1900() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let sql = "SELECT STRFTIME(STRPTIME('07:08:09', '%H:%M:%S'), '%Y-%m-%d %H:%M:%S') AS v";
    let expected: String = duck.query_row(sql, [], |row| row.get(0))?;
    let result = engine.execute_sql(sql)?;
    assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()));
    Ok(())
}

#[test]
fn make_time_rejects_out_of_range_parts() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT CAST(MAKE_TIME(1,0,60) AS VARCHAR) AS v")?;
    assert_eq!(result.column("v")?.str()?.get(0), Some("01:01:00"));
    for expression in ["MAKE_TIME(1,60,0)", "MAKE_TIME(1,-1,0)", "MAKE_TIME(-1,0,0)", "MAKE_TIME(25,0,0)", "MAKE_TIME(1,0,61)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS t")).is_err(), "{expression}");
    }
    Ok(())
}

#[test]
fn to_char_rejects_numeric_values_instead_of_panicking() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let error = engine.execute_sql("SELECT TO_CHAR(1234.5, '9999.99') AS v").err();
    assert!(error.is_some(), "numeric TO_CHAR should fail closed");
    Ok(())
}

#[test]
fn timezone_hour_and_minute_match_naive_timestamps() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let sql = "SELECT CAST(TIMEZONE_HOUR(TIMESTAMP '2024-03-05 10:00:00') AS VARCHAR) AS h, CAST(TIMEZONE_MINUTE(CAST(NULL AS TIMESTAMP)) AS VARCHAR) AS m";
    let expected: (String, Option<String>) = duck.query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let result = engine.execute_sql(sql)?;
    assert_eq!(result.column("h")?.str()?.get(0), Some(expected.0.as_str()));
    assert_eq!(result.column("m")?.str()?.get(0), expected.1.as_deref());
    let sql = "SELECT CAST(EPOCH_US(TIMEZONE('UTC', TIMESTAMP '2024-03-05 10:00:00')) AS VARCHAR) AS v";
    let expected: String = duck.query_row(sql, [], |row| row.get(0))?;
    let result = engine.execute_sql(sql)?;
    assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()));
    assert!(engine.execute_sql("SELECT TIMEZONE('America/New_York', TIMESTAMP '2024-03-05 10:00:00') AS v").is_err());
    assert!(engine.execute_sql("SELECT TIMEZONE('UTC', TIME '10:00:00') AS v").is_err());
    assert!(engine.execute_sql("SELECT TIMEZONE('UTC', 'x') AS v").is_err());
    for expression in ["TIMEZONE_HOUR('x')", "TIMEZONE_MINUTE('x')", "TIMEZONE_HOUR(DATE '2024-01-01')", "TIMEZONE_HOUR(TIME '10:00:00')"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "{expression}");
    }
    Ok(())
}

#[test]
fn get_current_timestamp_is_an_alias() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT CAST(GET_CURRENT_TIMESTAMP() AS DATE) = CAST(CURRENT_TIMESTAMP() AS DATE) AS same")?;
    assert_eq!(result.column("same")?.bool()?.get(0), Some(true));
    Ok(())
}

#[test]
fn to_timestamp_keeps_fractional_seconds() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let sql = "SELECT CAST(EPOCH_US(TO_TIMESTAMP(1.5)) AS VARCHAR) AS v";
    let expected: String = duck.query_row(sql, [], |row| row.get(0))?;
    let result = engine.execute_sql(sql)?;
    assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()));
    assert!(engine.execute_sql("SELECT TO_TIMESTAMP('x') AS v").is_err());
    assert!(engine.execute_sql("SELECT TO_TIMESTAMP('NaN') AS v").is_err());
    assert!(engine.execute_sql("SELECT TO_TIMESTAMP('Infinity') AS v").is_err());
    Ok(())
}

#[test]
fn make_time_rejects_non_numeric_parts() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    assert!(engine.execute_sql("SELECT MAKE_TIME('a', 0, 0) AS t").is_err());
    let result = engine.execute_sql("SELECT CAST(MAKE_TIME('1', 0, 0) AS VARCHAR) AS t")?;
    assert_eq!(result.column("t")?.str()?.get(0), Some("01:00:00"));
    Ok(())
}

#[test]
fn transaction_timestamp_is_an_alias() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT CAST(TRANSACTION_TIMESTAMP() AS DATE) = CAST(CURRENT_TIMESTAMP() AS DATE) AS same")?;
    assert_eq!(result.column("same")?.bool()?.get(0), Some(true));
    Ok(())
}

#[test]
fn epoch_functions_cover_time_and_reject_text() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "EPOCH_MS(TIME '10:00:00')",
        "EPOCH_US(TIME '10:00:00')",
        "EPOCH_NS(TIME '10:00:00')",
        "EPOCH(TIME '10:00:00')",
        "EPOCH(TIMESTAMP '1970-01-01 00:00:01.5')",
        "EPOCH_MS(DATE '1970-01-02')",
        "EPOCH_US(TIMESTAMP '1970-01-01 00:00:01.5')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    assert!(engine.execute_sql("SELECT EPOCH_MS('x') AS v").is_err());
    Ok(())
}

#[test]
fn make_timestamp_epoch_helpers_reject_text() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT MAKE_TIMESTAMP_MS('x') AS v",
        "SELECT MAKE_TIMESTAMP_NS('x') AS v",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql}");
    }
    let result = engine.execute_sql("SELECT CAST(MAKE_TIMESTAMP_MS('1') AS VARCHAR) AS v")?;
    assert_eq!(result.column("v")?.str()?.get(0), Some("1970-01-01 00:00:00.001"));
    Ok(())
}

#[test]
fn julian_rejects_non_temporal_values() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT JULIAN('x') AS v",
        "SELECT JULIAN(5) AS v",
        "SELECT JULIAN(TIME '10:00:00') AS v",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn date_diff_supports_time_inputs() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "DATE_DIFF('minute', TIME '10:00:30', TIME '10:05:00')",
        "DATE_DIFF('hour', TIME '10:59:00', TIME '11:00:00')",
        "DATE_DIFF('second', TIME '10:00:00', TIME '10:05:30')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    Ok(())
}

#[test]
fn weekday_numbering_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for day in ["2024-01-07", "2024-01-08", "2024-01-10", "2024-01-13"] {
        for function in ["DAYOFWEEK", "WEEKDAY", "ISODOW"] {
            let expression = format!("{function}(DATE '{day}')");
            let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
            let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
            let result = engine.execute_sql(&sql)?;
            let actual = result.column("v")?.str()?.get(0).unwrap_or("").to_string();
            assert_eq!(actual, expected, "{expression}");
        }
    }
    Ok(())
}

#[test]
fn date_trunc_of_date_returns_timestamp_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "DATE_TRUNC('day', DATE '2024-05-15')",
        "DATE_TRUNC('month', DATE '2024-05-15')",
        "DATE_TRUNC('year', DATE '2024-05-15')",
    ] {
        // Timestamp text keeps six fraction digits here, so compare the date part.
        let sql = format!("SELECT CAST(CAST({expression} AS DATE) AS VARCHAR) AS v");
        let column = engine.execute_sql(&sql)?.column("v")?.clone();
        assert_eq!(column.dtype(), &DataType::String, "{expression}");
        let ours = column.str()?.get(0).map(str::to_string);
        let theirs: Option<String> = duck.query_row(&sql, [], |row| row.get(0))?;
        assert_eq!(ours, theirs, "{expression}");
        let dtype = engine.execute_sql(&format!("SELECT {expression} AS v"))?.column("v")?.dtype().clone();
        assert!(matches!(dtype, DataType::Datetime(TimeUnit::Microseconds, None)), "{expression}: {dtype:?}");
    }
    Ok(())
}

#[test]
fn subsecond_intervals_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (expression, expected) in [
        (
            "TIMESTAMP '2024-01-31 00:00:00' + INTERVAL '500 microseconds'",
            "TIMESTAMP '2024-01-31 00:00:00.000500'",
        ),
        (
            "TIMESTAMP '2024-01-31 00:00:00' + INTERVAL '500 milliseconds'",
            "TIMESTAMP '2024-01-31 00:00:00.500000'",
        ),
        (
            "TIMESTAMP '2024-01-31 00:00:00' + INTERVAL '1 millisecond 500 microseconds'",
            "TIMESTAMP '2024-01-31 00:00:00.001500'",
        ),
    ] {
        let sql = format!("SELECT ({expression}) = {expected} AS v");
        let ours = engine.execute_sql(&sql)?.column("v")?.bool()?.get(0);
        let theirs: Option<bool> = duck.query_row(&sql, [], |row| row.get(0))?;
        assert_eq!(ours, theirs, "{expression}");
        assert_eq!(ours, Some(true), "{expression}");
    }
    Ok(())
}

#[test]
fn subsecond_date_diff_and_extract_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "DATE_DIFF('millisecond', TIMESTAMP '2024-01-31 00:00:00', TIMESTAMP '2024-01-31 00:00:00.123456')",
        "DATE_DIFF('microsecond', TIMESTAMP '2024-01-31 00:00:00', TIMESTAMP '2024-01-31 00:00:00.123456')",
        "DATE_PART('millisecond', TIMESTAMP '2024-01-31 00:00:00.123456')",
        "DATE_PART('microsecond', TIMESTAMP '2024-01-31 00:00:00.123456')",
        "EXTRACT(MILLISECOND FROM TIMESTAMP '2024-01-31 00:00:00.123456')",
        "EXTRACT(MICROSECOND FROM TIMESTAMP '2024-01-31 00:00:00.123456')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let ours = engine.execute_sql(&sql)?.column("v")?.str()?.get(0).map(str::to_string);
        let theirs: Option<String> = duck.query_row(&sql, [], |row| row.get(0))?;
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn subsecond_intervals_on_dates_produce_timestamps() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (expression, expected) in [
        (
            "DATE '2024-01-31' + INTERVAL '500 microseconds'",
            "TIMESTAMP '2024-01-31 00:00:00.000500'",
        ),
        (
            "DATE '2024-01-31' + INTERVAL '500 milliseconds'",
            "TIMESTAMP '2024-01-31 00:00:00.500000'",
        ),
        (
            "DATE '2024-01-31' + INTERVAL '1 day 500 microseconds'",
            "TIMESTAMP '2024-02-01 00:00:00.000500'",
        ),
        (
            "DATE_ADD(DATE '2024-01-31', INTERVAL '500 microseconds')",
            "TIMESTAMP '2024-01-31 00:00:00.000500'",
        ),
    ] {
        let sql = format!("SELECT ({expression}) = {expected} AS v");
        let ours = engine.execute_sql(&sql)?.column("v")?.bool()?.get(0);
        let theirs: Option<bool> = duck.query_row(&sql, [], |row| row.get(0))?;
        assert_eq!(ours, Some(true), "{expression}");
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn subsecond_intervals_shift_time_values() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (expression, expected) in [
        ("TIME '00:00:00' + INTERVAL '500 microseconds'", "TIME '00:00:00.0005'"),
        ("TIME '00:00:00' + INTERVAL '500 milliseconds'", "TIME '00:00:00.5'"),
        ("TIME '00:00:00' - INTERVAL '1 millisecond'", "TIME '23:59:59.999'"),
        ("TIME '23:59:59.999' + INTERVAL '1 millisecond'", "TIME '00:00:00'"),
    ] {
        let sql = format!("SELECT ({expression}) = {expected} AS v");
        let ours = engine.execute_sql(&sql)?.column("v")?.bool()?.get(0);
        let theirs: Option<bool> = duck.query_row(&sql, [], |row| row.get(0))?;
        assert_eq!(ours, Some(true), "{expression}");
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn date_function_parses_text_and_timestamps() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "DATE('2024-01-31')",
        "DATE('2024-01-31 12:30:45')",
        "DATE(TIMESTAMP '2024-01-31 12:30:45')",
        "DATE(DATE '2024-01-31')",
        "DATE(NULL)",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let ours = engine.execute_sql(&sql)?.column("v")?.str()?.get(0).map(str::to_string);
        let theirs: Option<String> = duck.query_row(&sql, [], |row| row.get(0))?;
        assert_eq!(ours, theirs, "{expression}");
    }
    assert!(engine.execute_sql("SELECT DATE('bad') AS v").is_err());
    assert!(duck.query_row("SELECT DATE('bad') AS v", [], |row| row.get::<_, Option<String>>(0)).is_err());
    Ok(())
}

#[test]
fn date_plus_any_interval_returns_timestamp() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (expression, expected) in [
        ("DATE '2024-01-31' + INTERVAL 1 DAY", "TIMESTAMP '2024-02-01 00:00:00'"),
        ("DATE '2024-01-31' + INTERVAL 1 MONTH", "TIMESTAMP '2024-02-29 00:00:00'"),
        ("DATE_ADD(DATE '2024-01-31', INTERVAL 1 YEAR)", "TIMESTAMP '2025-01-31 00:00:00'"),
    ] {
        let sql = format!("SELECT ({expression}) = {expected} AS v");
        let ours = engine.execute_sql(&sql)?.column("v")?.bool()?.get(0);
        let theirs: Option<bool> = duck.query_row(&sql, [], |row| row.get(0))?;
        assert_eq!(ours, Some(true), "{expression}");
        assert_eq!(ours, theirs, "{expression}");
        let dtype = engine.execute_sql(&format!("SELECT {expression} AS v"))?.column("v")?.dtype().clone();
        assert!(matches!(dtype, DataType::Datetime(TimeUnit::Microseconds, None)), "{expression}: {dtype:?}");
    }
    Ok(())
}

#[test]
fn interval_shift_types_distinguish_dates_from_integer_days() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (expression, expected) in [
        ("INTERVAL 1 DAY + DATE '2024-01-31'", "TIMESTAMP '2024-02-01 00:00:00'"),
        ("INTERVAL 1 MONTH + DATE '2024-01-31'", "TIMESTAMP '2024-02-29 00:00:00'"),
    ] {
        let sql = format!("SELECT ({expression}) = {expected} AS v");
        let ours = engine.execute_sql(&sql)?.column("v")?.bool()?.get(0);
        let theirs: Option<bool> = duck.query_row(&sql, [], |row| row.get(0))?;
        assert_eq!(ours, Some(true), "{expression}");
        assert_eq!(ours, theirs, "{expression}");
        let dtype = engine.execute_sql(&format!("SELECT {expression} AS v"))?.column("v")?.dtype().clone();
        assert!(matches!(dtype, DataType::Datetime(TimeUnit::Microseconds, None)), "{expression}: {dtype:?}");
    }
    for expression in ["DATE_ADD(DATE '2024-01-31', 1)", "DATE_SUB(DATE '2024-01-31', 1)"] {
        let dtype = engine.execute_sql(&format!("SELECT {expression} AS v"))?.column("v")?.dtype().clone();
        assert_eq!(dtype, DataType::Date, "{expression}");
    }
    Ok(())
}

#[test]
fn dateadd_shifts_time_values() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for (expression, expected) in [
        ("DATEADD('hour', 2, TIME '12:30:45')", "TIME '14:30:45'"),
        ("DATEADD('minute', -90, TIME '01:00:00')", "TIME '23:30:00'"),
        ("DATEADD('second', 30, TIME '23:59:45')", "TIME '00:00:15'"),
        ("DATEADD('day', 1, TIME '12:30:45')", "TIME '12:30:45'"),
        ("DATEADD('millisecond', 500, TIME '00:00:00')", "TIME '00:00:00.5'"),
        ("DATEADD('nanosecond', 500, TIME '00:00:00')", "TIME '00:00:00'"),
        ("DATEADD('nanosecond', -500, TIME '00:00:00')", "TIME '23:59:59.999999'"),
        ("DATEADD('nanosecond', 1500, TIME '00:00:00')", "TIME '00:00:00.000001'"),
    ] {
        let sql = format!("SELECT ({expression}) = {expected} AS v");
        let value = engine.execute_sql(&sql)?.column("v")?.bool()?.get(0);
        assert_eq!(value, Some(true), "{expression}");
    }
    Ok(())
}
