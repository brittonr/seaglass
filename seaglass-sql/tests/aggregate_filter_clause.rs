use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn filter_clauses_restrict_the_rows_an_aggregate_reads() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!(
        "g" => ["a", "a", "b", "b"],
        "d" => [1_i64, 2, 3, 4],
        "v" => [Some(10_i64), None, Some(30), Some(40)],
        "s" => ["x", "y", "FILTER (WHERE", "z"]
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let grouped = engine.execute_sql(
        "SELECT g, COUNT(*) FILTER (WHERE d > 1) AS c, SUM(v) filter (where d < 4) AS s FROM t GROUP BY g ORDER BY g",
    )?;
    assert_eq!(grouped.column("c")?.cast(&DataType::Int64)?.i64()?.iter().collect::<Vec<_>>(), [Some(1), Some(2)]);
    assert_eq!(grouped.column("s")?.i64()?.iter().collect::<Vec<_>>(), [Some(10), Some(30)]);
    // Before OVER, the filter applies inside the window.
    let windowed = engine.execute_sql("SELECT SUM(v) FILTER (WHERE d > 1) OVER (PARTITION BY g) AS w FROM t ORDER BY d")?;
    assert_eq!(windowed.column("w")?.i64()?.iter().collect::<Vec<_>>(), [None, None, Some(70), Some(70)]);
    // A string literal that spells the clause is left alone.
    let literal = engine.execute_sql("SELECT s FROM t WHERE s = 'FILTER (WHERE'")?;
    assert_eq!(literal.height(), 1);
    assert!(seaglass_sql::engine::statement_translator::validate_query(
        "SELECT COUNT(*) FILTER (WHERE x > 1) FROM input"
    )
    .is_ok());
    Ok(())
}

#[test]
fn array_agg_filter_drops_rows_and_keeps_null_elements(
) -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE t (k BIGINT, s VARCHAR, v BIGINT); \
         INSERT INTO t VALUES (1,'b',10),(2,'a',20),(3,NULL,30),(4,'a',NULL),(5,'c',50);",
    )?;
    let frame = df!(
        "k" => [Some(1_i64), Some(2), Some(3), Some(4), Some(5)],
        "s" => [Some("b"), Some("a"), None, Some("a"), Some("c")],
        "v" => [Some(10_i64), Some(20), Some(30), None, Some(50)]
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;

    let text_list = |sql: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        let frame = engine.execute_sql(sql)?;
        let list = frame.column("a")?.list()?;
        Ok(list.get_as_series(0).ok_or("missing list")?.str()?.iter().map(|value| value.map(str::to_string)).collect())
    };
    assert_eq!(
        text_list("SELECT ARRAY_AGG(s ORDER BY k) FILTER (WHERE v > 15) AS a FROM t")?,
        [Some("a".to_string()), None, Some("c".to_string())],
        "filtered rows must be dropped, not kept as NULL elements"
    );
    assert_eq!(
        text_list("SELECT LIST(s) FILTER (WHERE v > 15) AS a FROM t")?,
        [Some("a".to_string()), None, Some("c".to_string())]
    );

    let numbers = engine.execute_sql(
        "SELECT ARRAY_AGG(v ORDER BY v) FILTER (WHERE v > 15) AS a FROM t",
    )?;
    let values: Vec<Option<i64>> = numbers
        .column("a")?
        .list()?
        .get_as_series(0)
        .ok_or("missing list")?
        .i64()?
        .iter()
        .collect();
    assert_eq!(values, [Some(20), Some(30), Some(50)]);

    let constants = engine.execute_sql("SELECT ARRAY_AGG(42) FILTER (WHERE v > 15) AS a FROM t")?;
    let values: Vec<Option<i32>> = constants
        .column("a")?
        .list()?
        .get_as_series(0)
        .ok_or("missing list")?
        .i32()?
        .iter()
        .collect();
    assert_eq!(values, [Some(42), Some(42), Some(42)]);

    // No row passes the filter: NULL, matching DuckDB, not an empty list.
    let empty = engine.execute_sql("SELECT ARRAY_AGG(s) FILTER (WHERE v > 100) AS a FROM t")?;
    assert_eq!(empty.column("a")?.null_count(), 1);
    Ok(())
}

#[test]
fn an_unknown_filter_condition_keeps_no_rows() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("x" => [Some(1_i64), Some(2), None])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let count = engine.execute_sql("SELECT COUNT(*) FILTER (WHERE NULL) AS c FROM t")?;
    assert_eq!(count.column("c")?.cast(&DataType::Int64)?.i64()?.get(0), Some(0));
    let sum = engine.execute_sql("SELECT SUM(x) FILTER (WHERE (NULL)) AS s FROM t")?;
    assert_eq!(sum.column("s")?.null_count(), 1);
    let case = engine.execute_sql("SELECT CASE WHEN (NULL) THEN 1 ELSE 2 END AS a")?;
    assert_eq!(case.column("a")?.get(0)?.try_extract::<i32>()?, 2);
    // Numeric conditions are truthy; text conditions need an explicit cast.
    let message = engine
        .execute_sql("SELECT COUNT(*) AS c FROM t WHERE 'true'")
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("text is not a Boolean condition"), "{message}");
    Ok(())
}
