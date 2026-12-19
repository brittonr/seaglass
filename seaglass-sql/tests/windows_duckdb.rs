//! Window functions compared with DuckDB over partitions with NULL keys, NULL values,
//! ties, and text.
use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn window_functions_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE a AS SELECT * FROM (VALUES (1,'x',10),(2,'y',NULL),(2,'y2',20),(NULL,'n',30),(4,'z',40)) v(id, s, n)",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "a",
        &df!(
            "id" => [Some(1_i32), Some(2), Some(2), None, Some(4)],
            "s" => ["x", "y", "y2", "n", "z"],
            "n" => [Some(10_i32), None, Some(20), Some(30), Some(40)]
        )?,
    )?;
    for window in [
        // Running MIN / MAX over text and numbers, per partition and whole-table.
        "MIN(s) OVER (PARTITION BY id ORDER BY s)",
        "MAX(s) OVER (ORDER BY n)",
        "MIN(s) OVER (ORDER BY n DESC)",
        "MIN(s) OVER (ORDER BY s ROWS BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "MAX(s) OVER (ORDER BY s ROWS BETWEEN CURRENT ROW AND UNBOUNDED FOLLOWING)",
        "MIN(n) OVER (ORDER BY s)",
        "MAX(CASE WHEN n > 15 THEN s END) OVER (ORDER BY s)",
        // Other frames and ranking.
        "SUM(n) OVER (ORDER BY s ROWS BETWEEN 1 PRECEDING AND 1 FOLLOWING)",
        "SUM(n) OVER (ORDER BY n RANGE BETWEEN 10 PRECEDING AND CURRENT ROW)",
        "SUM(n) OVER (ORDER BY s GROUPS BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "RANK() OVER (PARTITION BY id ORDER BY n)",
        "RANK_DENSE() OVER (PARTITION BY id ORDER BY n)",
        // DuckDB ignores an explicit frame on ranking helpers.
        "ROW_NUMBER() OVER (ORDER BY n ROWS BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "RANK() OVER (ORDER BY n ROWS BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "RANK_DENSE() OVER (ORDER BY n ROWS BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "PERCENT_RANK() OVER (ORDER BY n ROWS BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "CUME_DIST() OVER (ORDER BY n ROWS BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "FILL(n) OVER (ORDER BY id)",
        "FILL(n) OVER (ORDER BY id ROWS BETWEEN CURRENT ROW AND CURRENT ROW)",
        "NTILE(2) OVER (ORDER BY n ROWS BETWEEN CURRENT ROW AND CURRENT ROW)",
        "LAG(n) OVER (ORDER BY n ROWS BETWEEN CURRENT ROW AND CURRENT ROW)",
        "LEAD(n) OVER (ORDER BY n ROWS BETWEEN CURRENT ROW AND CURRENT ROW)",
        "COUNT_STAR() OVER (ORDER BY n)",
        "COUNT_STAR() OVER (ORDER BY s ROWS BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "COUNT_IF(n > 15) OVER (ORDER BY s)",
        "COUNT_IF(n > 15) OVER (ORDER BY s ROWS BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "SUM(1) OVER (ORDER BY n)",
        "SUM(1) OVER (ORDER BY s ROWS BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "AVG(1) OVER (ORDER BY n)",
        "COUNT(1) OVER (ORDER BY n)",
        "COUNT_IF(TRUE) OVER (ORDER BY n)",
        "COUNT_IF(FALSE) OVER (ORDER BY n)",
        "COUNT_IF(NULL) OVER (ORDER BY n)",
        "LEAD(n, 2, -1) OVER (ORDER BY s)",
        "NTH_VALUE(s, 2) OVER (ORDER BY s)",
        "CUME_DIST() OVER (ORDER BY id)",
    ] {
        let sql = format!("SELECT s, CAST({window} AS VARCHAR) AS v FROM a ORDER BY s");
        let mut statement = duck.prepare(&sql)?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(1))?.collect::<std::result::Result<_, _>>()?;
        let ours: Vec<Option<String>> =
            engine.execute_sql(&sql)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{window}");
    }
    Ok(())
}

#[test]
fn qualify_reads_unselected_columns_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE a AS SELECT * FROM (VALUES (1,'x',10),(2,'y',NULL),(2,'y2',20),(NULL,'n',30),(4,'z',40),(4,'z2',5)) v(id, s, n)",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "a",
        &df!(
            "id" => [Some(1_i32), Some(2), Some(2), None, Some(4), Some(4)],
            "s" => ["x", "y", "y2", "n", "z", "z2"],
            "n" => [Some(10_i32), None, Some(20), Some(30), Some(40), Some(5)]
        )?,
    )?;
    for query in [
        // QUALIFY reads columns the SELECT list drops; WHERE runs first, DISTINCT after.
        "SELECT s FROM a QUALIFY ROW_NUMBER() OVER (PARTITION BY id ORDER BY s DESC) = 1",
        "SELECT s FROM a WHERE n > 6 QUALIFY RANK() OVER (PARTITION BY id ORDER BY n) = 1",
        "SELECT DISTINCT id FROM a QUALIFY COUNT(*) OVER (PARTITION BY id) > 1",
        "SELECT s AS label FROM a QUALIFY MAX(n) OVER (PARTITION BY id) = n",
        // A window alias from the SELECT list still works.
        "SELECT s, ROW_NUMBER() OVER (PARTITION BY id ORDER BY n) AS rn FROM a QUALIFY rn = 1",
    ] {
        let mut statement = duck.prepare(&format!("SELECT CAST(v AS VARCHAR) FROM ({query}) AS q(v) ORDER BY 1"))?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
        let mut ours: Vec<Option<String>> = engine.execute_sql(query)?.columns()[0]
            .cast(&DataType::String)?
            .str()?
            .iter()
            .map(|value| value.map(String::from))
            .collect();
        ours.sort();
        assert_eq!(ours, theirs, "{query}");
    }
    Ok(())
}

#[test]
fn windows_over_grouped_aggregates_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE a AS SELECT * FROM (VALUES (1,10,'p'),(2,NULL,'p'),(2,20,'q'),(NULL,30,'q'),(4,40,'p'),(4,5,'q')) v(id, n, c)",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "a",
        &df!(
            "id" => [Some(1_i32), Some(2), Some(2), None, Some(4), Some(4)],
            "n" => [Some(10_i32), None, Some(20), Some(30), Some(40), Some(5)],
            "c" => ["p", "p", "q", "q", "p", "q"]
        )?,
    )?;
    for (query, columns) in [
        ("SELECT id, SUM(n) AS t, SUM(SUM(n)) OVER () AS total FROM a GROUP BY id", &["id", "t", "total"][..]),
        ("SELECT c, id, RANK() OVER (PARTITION BY c ORDER BY SUM(n) DESC) AS r FROM a GROUP BY c, id", &["c", "id", "r"]),
        ("SELECT id, COUNT(*), SUM(COUNT(*)) OVER (ORDER BY id) AS running FROM a GROUP BY id", &["id", "COUNT(*)", "running"]),
        ("SELECT a.c, MAX(n) - MIN(MAX(n)) OVER () AS d FROM a WHERE n > 5 GROUP BY a.c HAVING COUNT(*) > 1", &["c", "d"]),
        ("SELECT SUM(n) AS t, COUNT(*) OVER () AS groups FROM a GROUP BY c", &["t", "groups"]),
    ] {
        let result = engine.execute_sql(query)?;
        let names: Vec<String> = result.get_column_names().iter().map(|name| name.to_string()).collect();
        assert_eq!(names, columns, "{query}");
        let width = columns.len();
        let mut ours: Vec<String> = (0..result.height())
            .map(|row| {
                result.columns().iter().map(|column| column.get(row).map(|value| value.to_string()).unwrap_or_default()).collect::<Vec<_>>().join("|")
            })
            .collect();
        ours.sort();
        let casts: Vec<String> = (1..=width).map(|index| format!("CAST(#{index} AS VARCHAR)")).collect();
        let mut statement = duck.prepare(&format!("SELECT {} FROM ({query})", casts.join(", ")))?;
        let mut theirs: Vec<String> = statement
            .query_map([], |row| {
                Ok((0..width).map(|index| row.get::<_, Option<String>>(index).map(|value| value.unwrap_or_else(|| "null".to_string()))).collect::<std::result::Result<Vec<_>, _>>()?.join("|"))
            })?
            .collect::<std::result::Result<_, _>>()?;
        theirs.sort();
        let ours: Vec<String> = ours.iter().map(|row| row.replace('"', "")).collect();
        assert_eq!(ours, theirs, "{query}");
    }
    Ok(())
}

#[test]
fn window_and_qualify_aliases_match_case_insensitively(
) -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE t (k BIGINT, v BIGINT); INSERT INTO t VALUES (1,10),(1,20),(2,30);",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!("k" => [Some(1_i64), Some(1), Some(2)], "v" => [Some(10_i64), Some(20), Some(30)])?,
    )?;
    for sql in [
        "SELECT k AS x, CAST(ROW_NUMBER() OVER (ORDER BY k) AS BIGINT) AS r          FROM t QUALIFY R = 1 ORDER BY x",
        "SELECT k, CAST(SUM(v) OVER W AS BIGINT) AS s          FROM t WINDOW w AS (PARTITION BY k) ORDER BY k",
    ] {
        let ours_frame = engine.execute_sql(sql)?;
        let ours: Vec<(i64, i64)> = (0..ours_frame.height())
            .map(|row| {
                (
                    ours_frame
                        .columns()
                        .first()
                        .and_then(|column| column.get(row).ok())
                        .and_then(|value| value.try_extract::<i64>().ok())
                        .unwrap_or_default(),
                    ours_frame
                        .columns()
                        .get(1)
                        .and_then(|column| column.get(row).ok())
                        .and_then(|value| value.try_extract::<i64>().ok())
                        .unwrap_or_default(),
                )
            })
            .collect();
        let theirs: Vec<(i64, i64)> = duck
            .prepare(sql)?
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?
            .collect::<Result<_, _>>()?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn named_window_inheritance_expands_to_a_self_contained_spec(
) -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE t (g VARCHAR, k BIGINT, v BIGINT); \
         INSERT INTO t VALUES ('a',1,10),('a',2,20),('b',3,30),('b',4,40);",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!(
            "g" => ["a", "a", "b", "b"],
            "k" => [Some(1_i64), Some(2), Some(3), Some(4)],
            "v" => [Some(10_i64), Some(20), Some(30), Some(40)]
        )?,
    )?;
    let sums = |sql: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        let frame = engine.execute_sql(sql)?;
        Ok(frame.column("s")?.cast(&DataType::Int64)?.i64()?.iter().collect())
    };
    for (sql, expected) in [
        (
            "SELECT k, SUM(v) OVER w2 AS s FROM t \
             WINDOW w AS (PARTITION BY g), w2 AS (w ORDER BY k) ORDER BY k",
            [Some(10), Some(30), Some(30), Some(70)],
        ),
        (
            // A forward reference to a later definition resolves too.
            "SELECT k, SUM(v) OVER w2 AS s FROM t \
             WINDOW w2 AS (w ROWS BETWEEN 1 PRECEDING AND CURRENT ROW), \
                    w AS (PARTITION BY g ORDER BY k) ORDER BY k",
            [Some(10), Some(30), Some(30), Some(70)],
        ),
        (
            "SELECT k, SUM(v) OVER w2 AS s FROM t \
             WINDOW w AS (ORDER BY k), w2 AS (w ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) ORDER BY k",
            [Some(10), Some(30), Some(50), Some(70)],
        ),
    ] {
        let ours = sums(sql)?;
        assert_eq!(ours, expected, "{sql}");
        let theirs: Vec<Option<i64>> = duck
            .prepare(sql)?
            .query_map([], |row| row.get(1))?
            .collect::<Result<_, _>>()?;
        assert_eq!(ours, theirs, "{sql}");
    }
    // Two-level chain: SQL keeps the inherited partition, so the running sum is per `g`.
    // DuckDB's build drops the base partition here (10, 30, 60, 100), which would make the
    // window ignore `PARTITION BY g`.
    let chain = sums(
        "SELECT k, SUM(v) OVER w3 AS s FROM t \
         WINDOW w AS (PARTITION BY g), w2 AS (w), w3 AS (w2 ORDER BY k) ORDER BY k",
    )?;
    assert_eq!(chain, [Some(10), Some(30), Some(30), Some(70)]);
    Ok(())
}

#[test]
fn constant_window_order_keys_form_one_peer_group(
) -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE t (k BIGINT, v BIGINT); INSERT INTO t VALUES (1,10),(2,20),(3,30),(4,40);",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!(
            "k" => [Some(1_i64), Some(2), Some(3), Some(4)],
            "v" => [Some(10_i64), Some(20), Some(30), Some(40)]
        )?,
    )?;
    for sql in [
        "SELECT k, SUM(v) OVER (ORDER BY 1) AS s FROM t ORDER BY k",
        "SELECT k, SUM(v) OVER (ORDER BY 99) AS s FROM t ORDER BY k",
        "SELECT k, COUNT(*) OVER (ORDER BY 1) AS s FROM t ORDER BY k",
        "SELECT k, SUM(v) OVER (ORDER BY k, 1) AS s FROM t ORDER BY k",
        "SELECT k, SUM(v) OVER (ORDER BY 1, k) AS s FROM t ORDER BY k",
    ] {
        let ours_frame = engine.execute_sql(sql)?;
        let ours: Vec<Option<i64>> = ours_frame.column("s")?.cast(&DataType::Int64)?.i64()?.iter().collect();
        let theirs: Vec<Option<i64>> = duck
            .prepare(sql)?
            .query_map([], |row| row.get(1))?
            .collect::<Result<_, _>>()?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn negative_zero_partitions_with_zero() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("v" => [-0.0_f64, 0.0, 1.0])?)?;
    let frame = engine.execute_sql("SELECT v, COUNT(*) OVER (PARTITION BY v) AS c FROM t ORDER BY v")?;
    let counts: Vec<Option<i64>> = frame.column("c")?.cast(&DataType::Int64)?.i64()?.iter().collect();
    assert_eq!(counts, [Some(2), Some(2), Some(1)]);
    Ok(())
}

#[test]
fn fill_requires_exactly_one_order_by_expression() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT FILL(1) OVER () AS v");
    assert!(result.is_err(), "FILL without ORDER BY should fail");
    Ok(())
}
