use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn quoted_dates_compare_with_date_and_timestamp_columns() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("s" => ["2024-01-15", "2024-02-01"])?
        .lazy()
        .with_column(col("s").str().to_date(StrptimeOptions::default()).alias("d"))
        .with_column(col("s").str().to_datetime(None, None, StrptimeOptions::default(), lit("raise")).alias("ts"))
        .collect()?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let rows = |sql: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.column("s")?.str()?.iter().map(|value| value.map(str::to_string)).collect())
    };
    let first = vec![Some("2024-01-15".to_string())];
    let second = vec![Some("2024-02-01".to_string())];
    assert_eq!(rows("SELECT s FROM t WHERE d = '2024-01-15'")?, first);
    assert_eq!(rows("SELECT s FROM t WHERE '2024-01-20' < d")?, second);
    assert_eq!(rows("SELECT s FROM t WHERE d BETWEEN '2024-01-01' AND '2024-01-31'")?, first);
    assert_eq!(rows("SELECT s FROM t WHERE d IN ('2024-01-15', '2024-03-01')")?, first);
    // A date-only text against a timestamp means midnight.
    assert_eq!(rows("SELECT s FROM t WHERE ts >= '2024-01-16'")?, second);
    assert_eq!(rows("SELECT s FROM t WHERE ts < '2024-01-15 00:00:01'")?, first);
    // A text column still compares as text.
    assert_eq!(rows("SELECT s FROM t WHERE s = '2024-01-15'")?, first);
    let error = engine.execute_sql("SELECT s FROM t WHERE d = 'soon'").expect_err("not a date");
    assert!(error.to_string().contains("'soon' is not a valid date"), "{error}");
    Ok(())
}
