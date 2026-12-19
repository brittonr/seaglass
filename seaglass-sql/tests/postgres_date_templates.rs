use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn to_char_and_to_date_read_postgresql_templates() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("d" => ["2024-01-05", "2024-12-31"], "ts" => ["05/01/2024 09:07:03", "31/12/2024 23:59:59"])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let text = |sql: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        let result = engine.execute_sql(sql)?;
        Ok(result.columns()[0].str()?.iter().map(|value| value.map(str::to_string)).collect())
    };
    // `YYYY-MM` used to come back as the literal text "YYYY-MM".
    assert_eq!(text("SELECT TO_CHAR(CAST(d AS DATE), 'YYYY-MM') FROM t")?, [Some("2024-01".into()), Some("2024-12".into())]);
    assert_eq!(text("SELECT TO_CHAR(CAST(d AS DATE), 'FMDD Mon YYYY') FROM t")?, [Some("5 Jan 2024".into()), Some("31 Dec 2024".into())]);
    assert_eq!(text("SELECT TO_CHAR(CAST(d AS DATE), '\"day\" DDD') FROM t")?, [Some("day 005".into()), Some("day 366".into())]);
    // A strftime format keeps working.
    assert_eq!(text("SELECT TO_CHAR(CAST(d AS DATE), '%Y/%m') FROM t")?, [Some("2024/01".into()), Some("2024/12".into())]);
    let parsed = engine.execute_sql("SELECT TO_TIMESTAMP(ts, 'DD/MM/YYYY HH24:MI:SS') AS at, TO_DATE(d, 'YYYY-MM-DD') AS day FROM t")?;
    assert_eq!(parsed.column("at")?.cast(&DataType::String)?.str()?.get(0), Some("2024-01-05 09:07:03.000"));
    assert_eq!(parsed.column("day")?.cast(&DataType::String)?.str()?.get(1), Some("2024-12-31"));
    let error = engine.execute_sql("SELECT TO_CHAR(CAST(d AS DATE), 'YYYY Q') FROM t").expect_err("quarter");
    assert!(error.to_string().contains("pattern 'Q' is not supported"), "{error}");
    Ok(())
}
