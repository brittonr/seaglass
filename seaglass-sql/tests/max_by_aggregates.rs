use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn max_by_and_min_by_pick_the_value_at_the_extreme_key() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!(
        "g" => ["a", "a", "a", "b", "c"],
        "d" => [Some(1_i64), Some(5), None, None, Some(2)],
        "s" => [Some("x"), Some("y"), Some("z"), Some("w"), None]
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT g, MAX_BY(s, d) AS mx, MIN_BY(s, d) AS mn, ARG_MAX(s, d) AS amx FROM t GROUP BY g ORDER BY g",
    )?;
    let strings = |name: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.str()?.iter().map(|value| value.map(str::to_string)).collect())
    };
    // b has only a NULL key; c's keyed row holds a NULL value.
    assert_eq!(strings("mx")?, [Some("y".to_string()), None, None]);
    assert_eq!(strings("mn")?, [Some("x".to_string()), None, None]);
    assert_eq!(strings("amx")?, strings("mx")?);
    let empty = engine.execute_sql("SELECT MAX_BY(s, d) AS m FROM t WHERE 1 = 0")?;
    assert_eq!(empty.column("m")?.null_count(), 1);
    let error = engine.execute_sql("SELECT MAX_BY(s) FROM t").expect_err("needs a key");
    assert!(error.to_string().contains("expects 2 arguments"), "{error}");
    Ok(())
}

#[test]
fn arg_null_variants_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE t (g VARCHAR, s VARCHAR, d INTEGER); INSERT INTO t VALUES ('a','x',1),('a','y',5),('a','z',NULL),('b','w',NULL),('b','q',NULL),('c',NULL,2),('c','r',3);",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!(
            "g" => ["a", "a", "a", "b", "b", "c", "c"],
            "s" => [Some("x"), Some("y"), Some("z"), Some("w"), Some("q"), None, Some("r")],
            "d" => [Some(1_i64), Some(5), None, None, None, Some(2), Some(3)]
        )?,
    )?;
    for function in ["ARG_MAX_NULL", "ARG_MIN_NULL", "ARG_MAX_NULLS_LAST", "ARG_MIN_NULLS_LAST"] {
        let query = format!(
            "SELECT g, CAST({function}(s, d) AS VARCHAR) AS v FROM t GROUP BY g ORDER BY g"
        );
        let mut statement = duck.prepare(&query)?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(1))?.collect::<std::result::Result<_, _>>()?;
        let ours: Vec<Option<String>> = engine.execute_sql(&query)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{query}");
        let window = format!(
            "SELECT g, CAST({function}(s, d) OVER (PARTITION BY g) AS VARCHAR) AS v FROM t ORDER BY g, d NULLS LAST"
        );
        let mut statement = duck.prepare(&window)?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(1))?.collect::<std::result::Result<_, _>>()?;
        let ours: Vec<Option<String>> = engine.execute_sql(&window)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{window}");
    }
    Ok(())
}
