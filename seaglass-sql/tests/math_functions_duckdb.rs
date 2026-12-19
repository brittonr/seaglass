//! Math functions compared with DuckDB over positive, negative, zero, negative zero, and
//! NULL inputs.
use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn math_functions_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let values: [Option<f64>; 7] = [Some(2.5), Some(-1.5), Some(0.0), None, Some(0.3), Some(3.0), Some(-0.0)];
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (k INTEGER, x DOUBLE)")?;
    for (key, value) in values.iter().enumerate() {
        duck.execute("INSERT INTO t VALUES (?, ?)", duckdb::params![i32::try_from(key)?, value])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("k" => (0..7).collect::<Vec<i32>>(), "x" => values)?)?;
    for expression in [
        "ASINH(x)",
        "ACOSH(x + 3)",
        // libm and DuckDB can differ in the last digit.
        "ROUND(ATANH(x / 4), 12)",
        "EVEN(x)",
        "EVEN(x * 3)",
        "FMOD(x, 1)",
        "FMOD(x, -0.7)",
        "NEXTAFTER(x, 0)",
        "NEXTAFTER(x, 10)",
        "NEXTAFTER(x, x)",
        "ATAN2(x, 1)",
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
fn round_decimal_literals_match_duckdb_exactly() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["ROUND(1.005, 2)", "ROUND(2.675, 2)", "ROUND(-1.005, 2)", "ROUND(1.0005, 3)"] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let theirs: Option<String> = duck.query_row(&sql, [], |row| row.get(0))?;
        let ours = engine.execute_sql(&sql)?.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}
