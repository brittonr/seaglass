//! A grouped SELECT may compute over its plain-column GROUP BY keys.

use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn expressions_over_group_keys_are_evaluated_per_group() -> Result<(), Box<dyn std::error::Error>> {
    let input = df!("r" => [Some("n"), Some("n"), None], "v" => [1_i64, 2, 3])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("input", &input)?;
    let frame = engine.execute_sql(
        "SELECT UPPER(r) AS u, COALESCE(r, 'none') AS label, SUM(v) AS s \
         FROM input GROUP BY r ORDER BY s",
    )?;
    let upper: Vec<Option<&str>> = frame.column("u")?.str()?.iter().collect();
    let labels: Vec<Option<&str>> = frame.column("label")?.str()?.iter().collect();
    assert_eq!(upper, [Some("N"), None]);
    assert_eq!(labels, [Some("n"), Some("none")]);

    let error = engine
        .execute_sql("SELECT UPPER(r) || v AS x, SUM(v) FROM input GROUP BY r")
        .expect_err("v is not a key");
    assert!(error.to_string().contains("is not a GROUP BY key"), "{error}");
    Ok(())
}
