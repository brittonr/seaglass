//! `x op ANY|SOME|ALL (SELECT ...)` checked against DuckDB itself.
use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn quantified_comparisons_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE a (k BIGINT, x BIGINT); CREATE TABLE b (x BIGINT);
         INSERT INTO a VALUES (1, 1), (2, 2), (3, NULL), (4, 3), (5, 5);
         INSERT INTO b VALUES (1), (2), (NULL), (4);",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("a", &df!("k" => [1_i64, 2, 3, 4, 5], "x" => [Some(1_i64), Some(2), None, Some(3), Some(5)])?)?;
    engine.register_table("b", &df!("x" => [Some(1_i64), Some(2), None, Some(4)])?)?;
    // Sets with a NULL, without, empty, all NULL, and a single value; a NULL left operand.
    let sets = [
        "SELECT x FROM b",
        "SELECT x FROM b WHERE x IS NOT NULL",
        "SELECT x FROM b WHERE x > 100",
        "SELECT x FROM b WHERE x IS NULL",
        "SELECT x FROM b WHERE x = 2",
    ];
    for op in ["=", "<>", "<", "<=", ">", ">="] {
        for quantifier in ["ANY", "SOME", "ALL"] {
            for set in sets {
                // As a value (three-valued) and as a filter.
                let value = format!("SELECT k, CAST(x {op} {quantifier} ({set}) AS VARCHAR) AS v FROM a ORDER BY k");
                let mut statement = duck.prepare(&value)?;
                let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(1))?.collect::<Result<_, _>>()?;
                let ours: Vec<Option<String>> =
                    engine.execute_sql(&value)?.column("v")?.str()?.iter().map(|text| text.map(String::from)).collect();
                assert_eq!(ours, theirs, "{value}");
                let filter = format!("SELECT k FROM a WHERE x {op} {quantifier} ({set}) ORDER BY k");
                let mut statement = duck.prepare(&filter)?;
                let theirs: Vec<i64> = statement.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
                let ours: Vec<i64> = engine.execute_sql(&filter)?.column("k")?.i64()?.iter().flatten().collect();
                assert_eq!(ours, theirs, "{filter}");
            }
        }
    }
    Ok(())
}
