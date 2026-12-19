//! GROUP BY / HAVING results checked against DuckDB itself.
use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn having_may_read_unselected_grouping_keys() -> Result<(), Box<dyn std::error::Error>> {
    let groups: [Option<&str>; 8] = [Some("a"), Some("a"), Some("b"), Some("b"), Some("b"), None, Some("c"), Some("a")];
    let kinds: [Option<&str>; 8] = [Some("x"), Some("y"), Some("x"), Some("x"), None, Some("y"), Some("y"), Some("x")];
    let numbers: [Option<i64>; 8] = [Some(1), Some(2), Some(3), None, Some(5), Some(6), Some(7), Some(8)];
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (g VARCHAR, h VARCHAR, n BIGINT)")?;
    for index in 0..groups.len() {
        duck.execute("INSERT INTO t VALUES (?, ?, ?)", duckdb::params![groups[index], kinds[index], numbers[index]])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("g" => groups, "h" => kinds, "n" => numbers)?)?;
    for sql in [
        "SELECT g, SUM(n) AS s FROM t GROUP BY g, h HAVING h IS NULL OR h = 'y'",
        "SELECT g, SUM(n) AS s FROM t GROUP BY g, h HAVING h = 'x' AND SUM(n) > 3",
        "SELECT g, SUM(n) AS s FROM t GROUP BY g, t.h HAVING t.h = 'x'",
        "SELECT g, SUM(n) AS s FROM t GROUP BY g, h HAVING COUNT(h) > 1",
        "SELECT g, h AS k, SUM(n) AS s FROM t GROUP BY g, h HAVING h = 'y'",
    ] {
        let read = |frame: &DataFrame| -> Result<Vec<String>, Box<dyn std::error::Error>> {
            let g = frame.column("g")?.str()?.clone();
            let s = frame.column("s")?.cast(&DataType::Int64)?;
            let s = s.i64()?;
            Ok((0..frame.height()).map(|row| format!("{:?}|{:?}", g.get(row), s.get(row))).collect())
        };
        let mut statement = duck.prepare(sql)?;
        let mut theirs: Vec<String> = statement
            .query_map([], |row| Ok(format!("{:?}|{:?}", row.get::<_, Option<String>>("g")?.as_deref(), row.get::<_, Option<i64>>("s")?)))?
            .collect::<Result<_, _>>()?;
        let mut ours = read(&engine.execute_sql(sql)?)?;
        theirs.sort();
        ours.sort();
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn alias_names_match_case_insensitively_in_grouped_queries(
) -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (k BIGINT); INSERT INTO t VALUES (1), (1), (2);")?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("k" => [Some(1_i64), Some(1), Some(2)])?)?;
    for sql in [
        "SELECT k AS x, COUNT(*) AS c FROM t GROUP BY X ORDER BY X",
        "SELECT k AS x, COUNT(*) AS c FROM t GROUP BY k ORDER BY X DESC",
        "SELECT k AS x, COUNT(*) AS c FROM t GROUP BY k HAVING C > 1",
        "SELECT k AS x, COUNT(*) AS c FROM t GROUP BY k HAVING C > 1 ORDER BY X",
    ] {
        let mut theirs: Vec<(i64, i64)> = duck
            .prepare(sql)?
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?
            .collect::<Result<_, _>>()?;
        let ours_frame = engine.execute_sql(sql)?;
        let x = ours_frame.column("x")?.cast(&DataType::Int64)?;
        let c = ours_frame.column("c")?.cast(&DataType::Int64)?;
        let x_values = x.i64()?;
        let c_values = c.i64()?;
        let mut ours: Vec<(i64, i64)> = (0..ours_frame.height())
            .map(|row| {
                (
                    x_values.get(row).unwrap_or_default(),
                    c_values.get(row).unwrap_or_default(),
                )
            })
            .collect();
        theirs.sort_unstable();
        ours.sort_unstable();
        assert_eq!(ours, theirs, "{sql}");
    }
    // A column name stays exact: `K` does not find column `k`.
    let message = engine
        .execute_sql("SELECT K FROM t")
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("unable to find column"), "{message}");
    Ok(())
}

#[test]
fn grouping_id_matches_duckdb_rollup_bits() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let sql = "SELECT CAST(GROUPING_ID(a, b) AS VARCHAR) AS g FROM (VALUES (1,2),(1,3)) v(a,b) GROUP BY ROLLUP(a,b)";
    let mut statement = duck.prepare(sql)?;
    let mut expected: Vec<String> = statement.query_map([], |row| row.get::<usize, String>(0))?.collect::<Result<_, _>>()?;
    let result = engine.execute_sql(sql)?;
    let mut actual: Vec<String> = result.column("g")?.str()?.iter().flatten().map(str::to_string).collect();
    expected.sort();
    actual.sort();
    assert_eq!(actual, expected);
    Ok(())
}

#[test]
fn grouping_id_without_grouping_levels_fails_closed() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let error = engine.execute_sql("SELECT GROUPING_ID(a) AS g FROM (VALUES (1)) v(a)").err().map(|error| error.to_string()).unwrap_or_default();
    assert!(error.contains("ROLLUP, CUBE, or GROUPING SETS"), "{error}");
    Ok(())
}
