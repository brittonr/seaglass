use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn within_group_percentiles_follow_postgresql() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("g" => ["a", "a", "a", "a", "b"], "v" => [Some(1_i64), Some(2), Some(3), Some(10), None])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT g, PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY v) AS med, \
         PERCENTILE_CONT(0.25) WITHIN GROUP (ORDER BY v DESC) AS q, \
         PERCENTILE_DISC(0.3) WITHIN GROUP (ORDER BY v) AS d, \
         PERCENTILE_DISC(0.5) WITHIN GROUP (ORDER BY v DESC) AS dd \
         FROM t GROUP BY g ORDER BY g",
    )?;
    // Group b holds only a NULL.
    assert_eq!(result.column("med")?.f64()?.iter().collect::<Vec<_>>(), [Some(2.5), None]);
    assert_eq!(result.column("q")?.f64()?.iter().collect::<Vec<_>>(), [Some(4.75), None]);
    assert_eq!(result.column("d")?.i64()?.iter().collect::<Vec<_>>(), [Some(2), None]);
    assert_eq!(result.column("dd")?.i64()?.iter().collect::<Vec<_>>(), [Some(3), None]);
    let plain = engine.execute_sql("SELECT PERCENTILE_CONT(v, 0.5) AS c, MODE() WITHIN GROUP (ORDER BY v) AS m FROM t")?;
    assert_eq!(plain.column("c")?.f64()?.get(0), Some(2.5));
    assert_eq!(plain.height(), 1);
    Ok(())
}

#[test]
fn quantile_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (g VARCHAR, v INTEGER); INSERT INTO t VALUES ('a',1),('a',2),('a',2),('a',3),('a',7),('b',NULL),('b',4);")?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!("g" => ["a", "a", "a", "a", "a", "b", "b"], "v" => [Some(1_i64), Some(2), Some(2), Some(3), Some(7), None, Some(4)])?,
    )?;
    for p in ["0", "0.25", "0.5", "0.75", "1", "-1", "-0.5", "-0.1"] {
        let query = format!("SELECT CAST(QUANTILE(v, {p}) AS VARCHAR) AS q FROM t");
        let theirs: Option<String> = duck.query_row(&query, [], |row| row.get(0))?;
        let ours = engine.execute_sql(&query)?.column("q")?.str()?.get(0).map(String::from);
        assert_eq!(ours, theirs, "{query}");
    }
    for position in ["1.1", "-1.1"] {
        let query = format!("SELECT QUANTILE(v, {position}) FROM t");
        assert!(engine.execute_sql(&query).is_err(), "{query}");
    }
    for position in ["0.5", "-0.5"] {
        let query = format!(
            "SELECT g, CAST(QUANTILE(v, {position}) OVER (PARTITION BY g) AS VARCHAR) AS q FROM t ORDER BY g, v NULLS LAST"
        );
        let mut statement = duck.prepare(&query)?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(1))?.collect::<std::result::Result<_, _>>()?;
        let ours: Vec<Option<String>> = engine.execute_sql(&query)?.column("q")?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{query}");
    }
    let query = "SELECT g, CAST(QUANTILE(v, 0.5) AS VARCHAR) AS q FROM t GROUP BY g ORDER BY g";
    let mut statement = duck.prepare(query)?;
    let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(1))?.collect::<std::result::Result<_, _>>()?;
    let ours: Vec<Option<String>> = engine.execute_sql(query)?.column("q")?.str()?.iter().map(|value| value.map(String::from)).collect();
    assert_eq!(ours, theirs, "{query}");
    Ok(())
}

#[test]
fn quantile_disc_and_cont_aliases_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (g VARCHAR, v INTEGER); INSERT INTO t VALUES ('a',1),('a',2),('a',2),('a',3),('a',7),('b',NULL),('b',4);")?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!("g" => ["a", "a", "a", "a", "a", "b", "b"], "v" => [Some(1_i64), Some(2), Some(2), Some(3), Some(7), None, Some(4)])?,
    )?;
    for function in ["QUANTILE_DISC", "QUANTILE_CONT"] {
        for position in ["0.3", "0.5"] {
            for suffix in ["", " OVER (PARTITION BY g)"] {
                let query = if suffix.is_empty() {
                    format!(
                        "SELECT g, CAST({function}(v, {position}) AS VARCHAR) AS q FROM t GROUP BY g ORDER BY g"
                    )
                } else {
                    format!(
                        "SELECT g, CAST({function}(v, {position}){suffix} AS VARCHAR) AS q FROM t ORDER BY g, v NULLS LAST"
                    )
                };
                let mut statement = duck.prepare(&query)?;
                let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(1))?.collect::<std::result::Result<_, _>>()?;
                let ours: Vec<Option<String>> = engine.execute_sql(&query)?.column("q")?.str()?.iter().map(|value| value.map(String::from)).collect();
                assert_eq!(ours, theirs, "{query}");
            }
        }
    }
    Ok(())
}
