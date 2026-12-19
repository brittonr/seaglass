//! Uncorrelated `IN (SELECT ...)`, `EXISTS`, and scalar subqueries.

use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

fn engine() -> Result<impl SqlEngine, Box<dyn std::error::Error>> {
    let input = df!("id" => [1_i64, 2, 3], "v" => [1.5_f64, 2.5, 3.5])?;
    let other = df!("id" => [1_i64, 2, 4], "z" => ["x", "y", "w"])?;
    let nulls = df!("id" => [Some(1_i64), None])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("input", &input)?;
    engine.register_table("other", &other)?;
    engine.register_table("nulls", &nulls)?;
    Ok(engine)
}

fn ids(engine: &impl SqlEngine, sql: &str) -> Result<Vec<i64>, Box<dyn std::error::Error>> {
    let frame = engine.execute_sql(sql)?;
    Ok(frame.column("id")?.i64()?.into_no_null_iter().collect())
}

#[test]
fn in_subqueries_filter_by_the_subquery_rows() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    assert_eq!(ids(&engine, "SELECT id FROM input WHERE id IN (SELECT id FROM other)")?, [1, 2]);
    assert_eq!(ids(&engine, "SELECT id FROM input WHERE id NOT IN (SELECT id FROM other)")?, [3]);
    let empty = "SELECT id FROM input WHERE id IN (SELECT id FROM other WHERE id > 100)";
    assert!(ids(&engine, empty)?.is_empty());
    let none_excluded = "SELECT id FROM input WHERE id NOT IN (SELECT id FROM other WHERE id > 100)";
    assert_eq!(ids(&engine, none_excluded)?, [1, 2, 3]);
    Ok(())
}

#[test]
fn not_in_a_subquery_with_a_null_keeps_no_rows() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    assert!(ids(&engine, "SELECT id FROM input WHERE id NOT IN (SELECT id FROM nulls)")?.is_empty());
    assert_eq!(ids(&engine, "SELECT id FROM input WHERE id IN (SELECT id FROM nulls)")?, [1]);
    Ok(())
}

#[test]
fn exists_and_scalar_subqueries_evaluate_once() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let exists = "SELECT id FROM input WHERE EXISTS (SELECT 1 FROM other WHERE id = 4)";
    assert_eq!(ids(&engine, exists)?, [1, 2, 3]);
    assert!(ids(&engine, "SELECT id FROM input WHERE NOT EXISTS (SELECT 1 FROM other)")?.is_empty());
    assert_eq!(ids(&engine, "SELECT id FROM input WHERE v > (SELECT AVG(v) FROM input)")?, [3]);

    let frame = engine.execute_sql("SELECT id, v - (SELECT AVG(v) FROM input) AS d FROM input")?;
    let deltas: Vec<f64> = frame.column("d")?.f64()?.into_no_null_iter().collect();
    assert_eq!(deltas, [-1.0, 0.0, 1.0]);
    Ok(())
}

#[test]
fn subqueries_the_planner_cannot_evaluate_fail_with_the_reason() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    for (sql, expected) in [
        (
            "SELECT id FROM input i WHERE EXISTS (SELECT 1 FROM other o WHERE o.id > i.id)",
            "correlated subqueries",
        ),
        ("SELECT id FROM input WHERE id = (SELECT id FROM other)", "returned 3 rows"),
        ("SELECT id FROM input WHERE id IN (SELECT id, z FROM other)", "compares 1 value(s) with a subquery returning 2 column(s)"),
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains(expected), "{sql}: {error}");
    }
    Ok(())
}

fn names_of(engine: &impl SqlEngine, sql: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let frame = engine.execute_sql(sql)?;
    Ok(frame.column("name")?.str()?.iter().flatten().map(str::to_string).collect())
}

#[test]
fn correlated_exists_runs_as_a_semi_or_anti_join() -> Result<(), Box<dyn std::error::Error>> {
    let people = df!("id" => [Some(1_i64), Some(2), Some(3), None], "name" => ["a", "b", "c", "d"])?;
    let orders = df!("pid" => [1_i64, 1, 2, 4], "z" => ["x", "x", "y", "w"])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("people", &people)?;
    engine.register_table("orders", &orders)?;

    let with_orders = "SELECT name FROM people p WHERE EXISTS (SELECT 1 FROM orders o WHERE o.pid = p.id)";
    assert_eq!(names_of(&engine, with_orders)?, ["a", "b"], "two matches keep one row");
    let without = "SELECT name FROM people p WHERE NOT EXISTS (SELECT 1 FROM orders o WHERE o.pid = p.id)";
    assert_eq!(names_of(&engine, without)?, ["c", "d"], "a NULL key has no match");
    let filtered = "SELECT name FROM people WHERE EXISTS \
                    (SELECT * FROM orders WHERE people.id = orders.pid AND orders.z = 'y') AND name <> 'q'";
    assert_eq!(names_of(&engine, filtered)?, ["b"]);

    let error = engine
        .execute_sql("SELECT name FROM people p WHERE EXISTS (SELECT 1 FROM orders o WHERE o.pid > p.id)")
        .expect_err("only equality correlation is decorrelated");
    assert!(error.to_string().contains("correlated subqueries"), "{error}");
    Ok(())
}

#[test]
fn correlated_in_runs_as_a_semi_join() -> Result<(), Box<dyn std::error::Error>> {
    let people = df!("id" => [1_i64, 2, 3], "name" => ["a", "b", "c"], "fav" => ["x", "q", "w"])?;
    let orders = df!("pid" => [1_i64, 1, 2, 3], "z" => ["x", "y", "y", "x"])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("people", &people)?;
    engine.register_table("orders", &orders)?;
    let favourite_ordered = "SELECT name FROM people p WHERE fav IN (SELECT z FROM orders o WHERE o.pid = p.id)";
    assert_eq!(names_of(&engine, favourite_ordered)?, ["a"]);

    let error = engine
        .execute_sql("SELECT name FROM people p WHERE fav NOT IN (SELECT z FROM orders o WHERE o.pid = p.id)")
        .expect_err("correlated NOT IN is not an anti join when the subquery yields NULL");
    assert!(error.to_string().contains("correlated subqueries"), "{error}");
    Ok(())
}

#[test]
fn correlated_scalar_aggregates_run_as_left_joins() -> Result<(), Box<dyn std::error::Error>> {
    let people = df!("id" => [Some(1_i64), Some(2), Some(3), None], "name" => ["a", "b", "c", "d"])?;
    let orders = df!("pid" => [1_i64, 1, 2], "amt" => [10_i64, 5, 7])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("people", &people)?;
    engine.register_table("orders", &orders)?;

    let frame = engine.execute_sql(
        "SELECT name, (SELECT COUNT(*) FROM orders o WHERE o.pid = p.id) AS n, \
         (SELECT SUM(amt) FROM orders o WHERE o.pid = p.id) AS total FROM people p",
    )?;
    let counts: Vec<i64> = frame.column("n")?.i64()?.into_no_null_iter().collect();
    let totals: Vec<Option<i64>> = frame.column("total")?.i64()?.iter().collect();
    assert_eq!(counts, [2, 1, 0, 0], "COUNT over no matching rows is 0");
    assert_eq!(totals, [Some(15), Some(7), None, None], "SUM over no rows is NULL");

    let filtered = "SELECT name FROM people p WHERE (SELECT MAX(amt) FROM orders o WHERE o.pid = p.id) > 6";
    assert_eq!(names_of(&engine, filtered)?, ["a", "b"]);

    let error = engine
        .execute_sql("SELECT name, (SELECT amt FROM orders o WHERE o.pid = p.id) AS a FROM people p")
        .expect_err("a non-aggregate correlated value may have several rows");
    assert!(error.to_string().contains("correlated subqueries"), "{error}");
    Ok(())
}
