use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn interval_literals_shift_by_calendar_units() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("d" => ["2024-01-31", "2024-03-01"], "ts" => ["2024-01-31 23:30:00", "2024-03-01 00:15:00"])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let text = |sql: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        let result = engine.execute_sql(sql)?;
        let column = result.columns()[0].cast(&DataType::String)?;
        Ok(column.str()?.iter().map(|value| value.map(str::to_string)).collect())
    };
    // Months follow the calendar: January 31 plus a month is February 29 in 2024.
    assert_eq!(text("SELECT CAST(d AS DATE) + INTERVAL '1 month' FROM t")?, [Some("2024-02-29 00:00:00.000000".into()), Some("2024-04-01 00:00:00.000000".into())]);
    assert_eq!(text("SELECT CAST(d AS DATE) - INTERVAL 1 DAY FROM t")?, [Some("2024-01-30 00:00:00.000000".into()), Some("2024-02-29 00:00:00.000000".into())]);
    assert_eq!(text("SELECT INTERVAL '1 year 2 days' + CAST(d AS DATE) FROM t")?, [Some("2025-02-02 00:00:00.000000".into()), Some("2025-03-03 00:00:00.000000".into())]);
    assert_eq!(text("SELECT DATE_ADD(CAST(d AS DATE), INTERVAL 2 WEEK) FROM t")?, [Some("2024-02-14 00:00:00.000000".into()), Some("2024-03-15 00:00:00.000000".into())]);
    assert_eq!(
        text("SELECT CAST(ts AS TIMESTAMP) + INTERVAL '45 minutes' FROM t")?,
        [Some("2024-02-01 00:15:00.000000".into()), Some("2024-03-01 01:00:00.000000".into())]
    );
    // A DATE cannot hold a time of day, so a sub-day amount keeps the time by returning
    // a TIMESTAMP; reading it as a Date used to drop the hours silently.
    assert_eq!(
        text("SELECT CAST(d AS DATE) + INTERVAL '2 hours' FROM t")?,
        [Some("2024-01-31 02:00:00.000000".into()), Some("2024-03-01 02:00:00.000000".into())]
    );
    assert_eq!(
        text("SELECT CAST(d AS DATE) + INTERVAL '1 day 2 hours' FROM t")?,
        [Some("2024-02-01 02:00:00.000000".into()), Some("2024-03-02 02:00:00.000000".into())]
    );
    assert_eq!(
        text("SELECT CAST(d AS DATE) - INTERVAL '2 hours' FROM t")?,
        [Some("2024-01-30 22:00:00.000000".into()), Some("2024-02-29 22:00:00.000000".into())]
    );
    assert_eq!(
        text("SELECT DATE_ADD(CAST(d AS DATE), INTERVAL '90 minutes') FROM t")?,
        [Some("2024-01-31 01:30:00.000000".into()), Some("2024-03-01 01:30:00.000000".into())]
    );
    let whole_day = engine.execute_sql("SELECT CAST(d AS DATE) + INTERVAL '1 day' AS v FROM t")?;
    assert!(matches!(whole_day.column("v")?.dtype(), DataType::Datetime(..)));
    let sub_day = engine.execute_sql("SELECT CAST(d AS DATE) + INTERVAL '2 hours' AS v FROM t")?;
    assert!(matches!(sub_day.column("v")?.dtype(), DataType::Datetime(..)));
    for (sql, expected) in [
        ("SELECT CAST(d AS DATE) + INTERVAL '1.5 days' FROM t", "whole numbers"),
        ("SELECT CAST(d AS DATE) + INTERVAL '1 fortnight' FROM t", "unknown unit"),
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains(expected), "{sql}: {error}");
    }
    seaglass_sql::engine::statement_translator::validate_query("SELECT d + INTERVAL '1 day' FROM input")?;
    Ok(())
}

#[test]
fn date_diff_with_a_unit_counts_calendar_boundaries() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("d" => ["2024-01-31"])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT DATE_DIFF('month', CAST(d AS DATE), DATE '2024-12-01') AS months, \
         DATE_DIFF(CAST(d AS DATE), DATE '2024-12-01') AS days FROM t",
    )?;
    // The three-argument DuckDB form takes a unit; the two-argument form stays start - end in days.
    assert_eq!(result.column("months")?.cast(&DataType::Int64)?.i64()?.get(0), Some(11));
    assert_eq!(result.column("days")?.cast(&DataType::Int64)?.i64()?.get(0), Some(-305));
    seaglass_sql::engine::statement_translator::validate_query("SELECT DATE_DIFF('day', a, b) FROM input")?;
    Ok(())
}

#[test]
fn integers_added_to_dates_count_days_and_keep_integer_types() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("s" => ["2024-01-31", "2024-02-28"], "small" => [1_i32, 2])?
        .lazy()
        .with_column(col("s").str().to_date(StrptimeOptions::default()).alias("d"))
        .collect()?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql("SELECT d + 1 AS next, d - 31 AS back, small - 1 AS small FROM t")?;
    let text = |name: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.cast(&DataType::String)?.str()?.iter().map(|value| value.map(str::to_string)).collect())
    };
    assert_eq!(text("next")?, [Some("2024-02-01".into()), Some("2024-02-29".into())]);
    assert_eq!(text("back")?, [Some("2023-12-31".into()), Some("2024-01-28".into())]);
    // An integer column keeps its own type, as with an untyped literal.
    assert_eq!(result.column("small")?.dtype(), &DataType::Int32);
    Ok(())
}

#[test]
fn time_intervals_shift_the_clock_within_a_day() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let text = |sql: &str| -> Result<(DataType, Option<String>), Box<dyn std::error::Error>> {
        let frame = engine.execute_sql(sql)?;
        let dtype = frame.columns()[0].dtype().clone();
        let value = frame.columns()[0].cast(&DataType::String)?.str()?.get(0).map(str::to_string);
        Ok((dtype, value))
    };
    for (sql, expected) in [
        ("SELECT TIME '10:00:00' + INTERVAL '1 hour'", "11:00:00"),
        ("SELECT TIME '23:30:00' + INTERVAL '2 hours'", "01:30:00"),
        ("SELECT TIME '00:30:00' - INTERVAL '1 hour'", "23:30:00"),
        ("SELECT TIME '10:00:00' + INTERVAL '25 hours'", "11:00:00"),
        ("SELECT TIME '10:00:00' + INTERVAL '1 day'", "10:00:00"),
        ("SELECT TIME '10:00:00' + INTERVAL '1 month'", "10:00:00"),
        ("SELECT INTERVAL '1 hour 30 minutes' + TIME '10:00:00'", "11:30:00"),
        ("SELECT CAST(TIMESTAMP '2024-03-05 23:45:00' AS TIME) + INTERVAL '30 minutes'", "00:15:00"),
    ] {
        let (dtype, value) = text(sql)?;
        assert_eq!(value.as_deref(), Some(expected), "{sql}");
        assert!(matches!(dtype, DataType::Time), "shifted TIME stays TIME: {sql}");
    }
    // A whole-day amount is not a clock change, so no time component is required.
    let (_, value) = text("SELECT TIME '10:00:00' + INTERVAL '0 hours'")?;
    assert_eq!(value.as_deref(), Some("10:00:00"));
    Ok(())
}
