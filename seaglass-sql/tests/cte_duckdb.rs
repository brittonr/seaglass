//! Common table expressions compared with DuckDB: column lists, recursion, and the
//! MATERIALIZED hint.
use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn ctes_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE a AS SELECT * FROM (VALUES (1, NULL), (2, 1), (3, 1), (4, 2)) v(id, parent)")?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("a", &df!("id" => [1_i32, 2, 3, 4], "parent" => [None, Some(1_i32), Some(1), Some(2)])?)?;
    for query in [
        // A column list names items whose SQL text repeats (`SELECT 1, 1`).
        "WITH RECURSIVE f(i, v) AS (SELECT 1, 1 UNION ALL SELECT i + 1, v * (i + 1) FROM f WHERE i < 10) SELECT MAX(v) FROM f",
        "WITH t(p, q) AS (SELECT 1, 1) SELECT p + q FROM t",
        "WITH t(p, q) AS (SELECT id, id FROM a) SELECT SUM(p) FROM t",
        "WITH t(k) AS (SELECT id FROM a UNION SELECT parent FROM a) SELECT COUNT(k) FROM t",
        // The MATERIALIZED hint is accepted and ignored; text in literals is untouched.
        "WITH t AS MATERIALIZED (SELECT id FROM a) SELECT COUNT(*) FROM t",
        "WITH t AS NOT MATERIALIZED (SELECT id FROM a), u AS MATERIALIZED (SELECT id FROM t) SELECT COUNT(*) FROM u",
        "SELECT 'AS MATERIALIZED (' AS x",
    ] {
        let mut statement = duck.prepare(&format!("SELECT CAST(v AS VARCHAR) FROM ({query}) AS q(v)"))?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
        let ours: Vec<Option<String>> = engine.execute_sql(query)?.columns()[0]
            .cast(&DataType::String)?
            .str()?
            .iter()
            .map(|value| value.map(String::from))
            .collect();
        assert_eq!(ours, theirs, "{query}");
    }
    Ok(())
}
