use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn row_values_match_any_listed_row() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("g" => [Some("a"), Some("a"), Some("b"), None], "d" => [1_i64, 2, 3, 1])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let ids = |sql: &str| -> Result<Vec<i64>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.column("d")?.i64()?.into_no_null_iter().collect())
    };
    assert_eq!(ids("SELECT d FROM t WHERE (g, d) IN (('a', 1), ('b', 3)) ORDER BY d")?, [1, 3]);
    // Literal row IN is null-safe: the NULL row matches no entry and is not unknown.
    assert_eq!(ids("SELECT d FROM t WHERE (g, d) NOT IN (('a', 1), ('b', 3)) ORDER BY d")?, [1, 2]);
    let flags = engine.execute_sql("SELECT (g, d) IN (('a', 1)) AS hit FROM t")?;
    assert_eq!(flags.column("hit")?.bool()?.iter().collect::<Vec<_>>(), [Some(true), Some(false), Some(false), Some(false)]);
    // DuckDB keeps SQL three-valued equality for subquery rows: a NULL field is unknown.
    let null_hit = engine.execute_sql("SELECT (1, NULL) IN ((1, NULL)) AS h, (2, NULL) IN ((2, 5)) AS g")?;
    assert_eq!(null_hit.column("h")?.bool()?.get(0), Some(true));
    assert_eq!(null_hit.column("g")?.bool()?.get(0), Some(false));
    let error = engine.execute_sql("SELECT d FROM t WHERE (g, d) IN (('a', 1, 2))").expect_err("width mismatch");
    assert!(error.to_string().contains("compares 2 values with a row of 3"), "{error}");
    Ok(())
}

#[test]
fn row_values_match_a_subquerys_rows() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!("a" => [Some(1_i64), Some(2), Some(3)], "b" => [Some(10_i64), None, Some(30)])?,
    )?;
    engine.register_table(
        "u",
        &df!("a" => [Some(1_i64), Some(2)], "b" => [Some(10_i64), Some(20)])?,
    )?;
    let flags = engine.execute_sql("SELECT (a, b) IN (SELECT a, b FROM u) AS m FROM t ORDER BY a")?;
    assert_eq!(flags.column("m")?.bool()?.iter().collect::<Vec<_>>(), [Some(true), None, Some(false)]);
    let flags = engine.execute_sql("SELECT (a, b) NOT IN (SELECT a, b FROM u) AS m FROM t ORDER BY a")?;
    assert_eq!(flags.column("m")?.bool()?.iter().collect::<Vec<_>>(), [Some(false), None, Some(true)]);
    let ids = engine.execute_sql("SELECT a FROM t WHERE (a, b) IN (SELECT a, b FROM u) ORDER BY a")?;
    assert_eq!(ids.column("a")?.i64()?.into_no_null_iter().collect::<Vec<_>>(), [1]);
    let error = engine
        .execute_sql("SELECT (a, b) IN (SELECT a FROM u) FROM t")
        .expect_err("width mismatch");
    assert!(error.to_string().contains("compares 2 value(s) with a subquery returning 1 column(s)"), "{error}");
    Ok(())
}

#[test]
fn rows_compare_with_is_distinct_from() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("a" => [Some(1_i64), None], "b" => [Some(2_i64), None])?)?;
    let flags = engine.execute_sql(
        "SELECT a, (a, b) IS DISTINCT FROM (1, 2) AS d, (a, b) IS NOT DISTINCT FROM (1, 2) AS n \
         FROM t ORDER BY a NULLS LAST",
    )?;
    assert_eq!(
        flags.column("d")?.bool()?.iter().collect::<Vec<_>>(),
        [Some(false), Some(true)]
    );
    assert_eq!(
        flags.column("n")?.bool()?.iter().collect::<Vec<_>>(),
        [Some(true), Some(false)]
    );
    // Null-safe: equal rows with NULL fields are not distinct.
    assert_eq!(
        engine.execute_sql("SELECT (1, NULL) IS DISTINCT FROM (1, NULL) AS r")?.column("r")?.bool()?.get(0),
        Some(false)
    );
    assert_eq!(
        engine.execute_sql("SELECT (1, NULL) IS NOT DISTINCT FROM (1, NULL) AS r")?.column("r")?.bool()?.get(0),
        Some(true)
    );
    assert_eq!(
        engine.execute_sql("SELECT (1, 2) IS DISTINCT FROM (NULL, NULL) AS r")?.column("r")?.bool()?.get(0),
        Some(true)
    );
    let error = engine
        .execute_sql("SELECT (1, 2) IS DISTINCT FROM (1) AS r")
        .expect_err("width mismatch");
    assert!(error.to_string().contains("compares 2 values with 1 values"), "{error}");
    Ok(())
}
