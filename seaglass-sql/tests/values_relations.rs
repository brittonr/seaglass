use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn values_lists_act_as_tables() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("id" => [1_i64, 2, 3])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let joined = engine.execute_sql(
        "SELECT x.m FROM t JOIN (VALUES (1, 'one'), (3, 'three')) AS x(n, m) ON t.id = x.n ORDER BY t.id",
    )?;
    let names: Vec<Option<&str>> = joined.column("m")?.str()?.iter().collect();
    assert_eq!(names, [Some("one"), Some("three")]);
    // Unnamed columns are column1, column2, ...; rows share a common type.
    let mixed = engine.execute_sql("SELECT * FROM (VALUES (1, 'a'), (2.5, NULL)) AS x")?;
    assert_eq!(mixed.get_column_names(), ["column1", "column2"]);
    assert_eq!(mixed.column("column1")?.dtype(), &DataType::Float64);
    let unioned = engine.execute_sql("SELECT id FROM t UNION ALL VALUES (9)")?;
    assert_eq!(unioned.height(), 4);
    // A column list renames any relation by position.
    assert_eq!(engine.execute_sql("SELECT a FROM t AS u(a)")?.height(), 3);
    for (sql, expected) in [
        ("SELECT * FROM (VALUES (1, 2), (3)) AS x", "every VALUES row needs 2 values"),
        ("SELECT * FROM t AS u(a, b)", "u names 2 columns but its relation has 1"),
        (
            "SELECT * FROM (VALUES (1, 2)) AS x(a, a)",
            "relation alias 'x' names column 'a' more than once",
        ),
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains(expected), "{sql}: {error}");
    }
    Ok(())
}

#[test]
fn union_by_name_aligns_columns_and_fills_missing_values() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("a", &df!("x" => [1_i32], "y" => ["a"])?)?;
    engine.register_table("b", &df!("y" => ["b"], "x" => [2_i32], "z" => [9_i32])?)?;
    let result = engine.execute_sql("SELECT * FROM a UNION BY NAME SELECT * FROM b ORDER BY x")?;
    assert_eq!(result.get_column_names(), ["x", "y", "z"]);
    assert_eq!(result.column("x")?.i32()?.iter().collect::<Vec<_>>(), [Some(1), Some(2)]);
    assert_eq!(result.column("y")?.str()?.iter().collect::<Vec<_>>(), [Some("a"), Some("b")]);
    assert_eq!(result.column("z")?.i32()?.iter().collect::<Vec<_>>(), [None, Some(9)]);
    let all = engine.execute_sql("SELECT * FROM a UNION ALL BY NAME SELECT * FROM b")?;
    assert_eq!(all.height(), 2);
    engine.register_table("c", &df!("x" => [3_i64], "y" => ["c"])?)?;
    let coerced = engine.execute_sql("SELECT * FROM a UNION ALL BY NAME SELECT * FROM c ORDER BY x")?;
    assert_eq!(coerced.column("x")?.dtype(), &DataType::Int64);
    assert_eq!(coerced.column("x")?.i64()?.iter().collect::<Vec<_>>(), [Some(1), Some(3)]);
    assert_eq!(coerced.column("y")?.str()?.iter().collect::<Vec<_>>(), [Some("a"), Some("c")]);
    let distinct = engine.execute_sql("SELECT * FROM a UNION DISTINCT BY NAME SELECT * FROM a")?;
    assert_eq!(distinct.height(), 1);
    Ok(())
}
