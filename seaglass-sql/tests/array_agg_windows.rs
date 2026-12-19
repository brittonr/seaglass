use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

fn lists(frame: &DataFrame, name: &str) -> Result<Vec<Vec<String>>, Box<dyn std::error::Error>> {
    let column = frame.column(name)?.list()?.clone();
    let mut rows = Vec::new();
    for index in 0..column.len() {
        let series = column.get_as_series(index).ok_or("NULL list")?;
        rows.push(series.str()?.iter().map(|item| item.unwrap_or_default().to_string()).collect());
    }
    Ok(rows)
}

#[test]
fn array_agg_windows_and_list_aggregates() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("g" => ["a", "a", "b"], "d" => [2_i64, 1, 3], "s" => ["x", "y", "z"])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let windowed = engine.execute_sql(
        "SELECT ARRAY_AGG(s ORDER BY d) OVER (PARTITION BY g) AS ordered FROM t ORDER BY d",
    )?;
    assert_eq!(lists(&windowed, "ordered")?, [vec!["y", "x"], vec!["y", "x"], vec!["z"]]);
    let grouped = engine.execute_sql("SELECT g, LIST(s ORDER BY d DESC) AS l FROM t GROUP BY g ORDER BY g")?;
    assert_eq!(lists(&grouped, "l")?, [vec!["x", "y"], vec!["z"]]);
    let error = engine
        .execute_sql("SELECT ARRAY_AGG(s) OVER (ORDER BY d) FROM t")
        .expect_err("running lists are not supported");
    assert!(error.to_string().contains("PARTITION BY only"), "{error}");
    Ok(())
}
