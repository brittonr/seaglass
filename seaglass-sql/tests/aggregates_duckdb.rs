//! Aggregates compared with DuckDB, grouped and as whole-partition windows, over groups
//! with NULLs, an all-NULL column, duplicates, and ties.
use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn aggregates_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let group = ["a", "a", "a", "b", "b", "c", "c", "c", "c"];
    let number: [Option<i64>; 9] = [Some(1), Some(2), Some(2), None, None, Some(5), Some(-3), Some(5), Some(9)];
    let float: [Option<f64>; 9] = [Some(1.5), None, Some(2.5), None, Some(4.0), Some(0.5), Some(0.25), Some(0.75), Some(-1.0)];
    let text: [Option<&str>; 9] = [Some("x"), Some("y"), Some("x"), None, Some("z"), Some("b"), Some("a"), Some("b"), None];
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (k INTEGER, g VARCHAR, n BIGINT, x DOUBLE, s VARCHAR)")?;
    for key in 0..9 {
        duck.execute(
            "INSERT INTO t VALUES (?, ?, ?, ?, ?)",
            duckdb::params![i32::try_from(key)?, group[key], number[key], float[key], text[key]],
        )?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!("k" => (0..9).collect::<Vec<i32>>(), "g" => group, "n" => number, "x" => float, "s" => text)?,
    )?;
    let aggregates = [
        "MODE(s)",
        "MODE(n)",
        "ARG_MAX(s, n)",
        "ARG_MIN(n, x)",
        "MAX_BY(s, k)",
        "MIN_BY(s, k)",
        "COUNT(DISTINCT n)",
        "SUM(n)",
        "MEDIAN(x)",
        "STRING_AGG(s, ',' ORDER BY s)",
        "BOOL_OR(n > 4)",
        "FIRST(s ORDER BY n)",
        "LAST(s ORDER BY k DESC)",
        "FIRST(n ORDER BY s DESC, k)",
        "LAST(k ORDER BY x)",
        "COUNT_STAR()",
        "MEAN(n)",
        "ARBITRARY(s)",
        "ARGMAX(s, n)",
        "ARGMIN(s, n)",
    ];
    for aggregate in aggregates {
        let mut queries = vec![format!("SELECT CAST({aggregate} AS VARCHAR) AS v FROM t GROUP BY g ORDER BY g")];
        // STRING_AGG ... ORDER BY has no whole-partition window form here.
        if !aggregate.contains("ORDER BY") {
            queries.push(format!("SELECT CAST({aggregate} OVER (PARTITION BY g) AS VARCHAR) AS v FROM t ORDER BY k"));
        }
        for sql in queries {
            let mut statement = duck.prepare(&sql)?;
            let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
            let ours: Vec<Option<String>> =
                engine.execute_sql(&sql)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
            assert_eq!(ours, theirs, "{sql}");
        }
    }
    Ok(())
}

#[test]
fn grouped_order_by_reads_unselected_group_keys_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE t AS SELECT * FROM (VALUES ('b', 1, 10), ('a', 2, 20), ('b', 3, 5), ('c', 1, NULL), ('a', 2, 7)) v(g, h, n)",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!("g" => ["b", "a", "b", "c", "a"], "h" => [1_i64, 2, 3, 1, 2], "n" => [Some(10_i64), Some(20), Some(5), None, Some(7)])?,
    )?;
    for query in [
        "SELECT SUM(n) AS v FROM t GROUP BY g ORDER BY g",
        "SELECT SUM(n) AS v FROM t GROUP BY g ORDER BY g DESC",
        "SELECT COUNT(*) AS v FROM t GROUP BY g, h ORDER BY h, g",
        "SELECT g AS v FROM t GROUP BY g, h ORDER BY h DESC, g",
        "SELECT SUM(n) AS v FROM t GROUP BY g ORDER BY UPPER(g) DESC",
        "SELECT SUM(n) AS v FROM t GROUP BY g ORDER BY g || 'x', SUM(n)",
        // An aggregate alias may reuse a GROUP BY key's name; ORDER BY and HAVING read the alias.
        "SELECT SUM(n) AS g FROM t GROUP BY g ORDER BY g",
        "SELECT SUM(n) AS g FROM t GROUP BY g HAVING SUM(n) > 10 ORDER BY g",
        "SELECT SUM(n) AS h FROM t GROUP BY g, h ORDER BY h",
    ] {
        let mut statement = duck.prepare(&format!("SELECT CAST(v AS VARCHAR) FROM ({query}) AS q(v)"))?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(query)?;
        assert_eq!(result.width(), 1, "{query}: hidden sort keys must not be output");
        let ours: Vec<Option<String>> =
            result.columns()[0].cast(&DataType::String)?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{query}");
    }
    Ok(())
}

#[test]
fn countif_alias_matches_count_if_and_duckdb_for_non_null_predicates() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE t (g VARCHAR, n BIGINT); INSERT INTO t VALUES ('a', 1), ('a', 2), ('b', 5), ('b', 6), ('b', NULL);",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!("g" => ["a", "a", "b", "b", "b"], "n" => [Some(1_i64), Some(2), Some(5), Some(6), None])?,
    )?;
    for query in [
        "SELECT g, CAST(COUNTIF(n > 4) AS VARCHAR) AS v FROM t GROUP BY g ORDER BY g",
        "SELECT g, CAST(COUNTIF(TRUE) AS VARCHAR) AS v FROM t GROUP BY g ORDER BY g",
    ] {
        let mut statement = duck.prepare(query)?;
        let theirs: Vec<(String, Option<String>)> = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(query)?;
        let groups: Vec<String> = result.column("g")?.str()?.iter().map(|value| value.unwrap_or_default().to_string()).collect();
        let ours: Vec<(String, Option<String>)> = groups
            .into_iter()
            .zip(result.column("v")?.str()?.iter().map(|value| value.map(String::from)))
            .collect();
        assert_eq!(ours, theirs, "{query}");
    }
    Ok(())
}

#[test]
fn count_star_returns_zero_without_input_rows() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (g VARCHAR)")?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("g" => Vec::<String>::new())?)?;
    let query = "SELECT CAST(COUNT_STAR() AS VARCHAR) AS v FROM t";
    let theirs: Option<String> = duck.query_row(query, [], |row| row.get(0))?;
    let ours = engine.execute_sql(query)?.column("v")?.str()?.get(0).map(String::from);
    assert_eq!(ours, theirs, "{query}");
    Ok(())
}

#[test]
fn count_if_window_and_empty_inputs_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE t (g VARCHAR, n BIGINT); INSERT INTO t VALUES ('a', 1), ('a', 2), ('a', NULL), ('b', NULL), ('b', NULL), ('c', 5), ('c', 3), ('c', NULL);",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!(
            "g" => ["a", "a", "a", "b", "b", "c", "c", "c"],
            "n" => [Some(1_i64), Some(2), None, None, None, Some(5), Some(3), None]
        )?,
    )?;
    let columns = ["g", "v"];
    for expression in ["COUNT_IF(n > 4)", "COUNT_IF(TRUE)", "COUNT_IF(NULL)"] {
        let query = format!(
            "SELECT g, CAST({expression} OVER (PARTITION BY g) AS VARCHAR) AS v FROM t ORDER BY g, n NULLS LAST"
        );
        let mut statement = duck.prepare(&query)?;
        let theirs: Vec<(String, Option<String>)> = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(&query)?;
        let groups: Vec<String> = result.column(columns[0])?.str()?.iter().map(|value| value.unwrap_or_default().to_string()).collect();
        let ours: Vec<(String, Option<String>)> = groups
            .into_iter()
            .zip(result.column(columns[1])?.str()?.iter().map(|value| value.map(String::from)))
            .collect();
        assert_eq!(ours, theirs, "{query}");
    }
    let query = "SELECT CAST(COUNT_IF(n > 4) AS VARCHAR) AS a, CAST(COUNT_IF(TRUE) AS VARCHAR) AS b, CAST(COUNT_IF(NULL) AS VARCHAR) AS c FROM t WHERE 1 = 0";
    let mut statement = duck.prepare(query)?;
    let theirs: (Option<String>, Option<String>, Option<String>) =
        statement.query_row([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    let result = engine.execute_sql(query)?;
    let ours = (
        result.column("a")?.str()?.get(0).map(String::from),
        result.column("b")?.str()?.get(0).map(String::from),
        result.column("c")?.str()?.get(0).map(String::from),
    );
    assert_eq!(ours, theirs, "{query}");
    Ok(())
}
