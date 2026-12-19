//! `GROUP BY` naming a SELECT alias groups by the aliased expression.

use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

fn engine() -> Result<impl SqlEngine, Box<dyn std::error::Error>> {
    let input = df!("name" => ["a", "A", "b", "c"], "v" => [1_i64, 2, 3, 4])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("input", &input)?;
    Ok(engine)
}

#[test]
fn an_alias_key_groups_by_its_expression() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let frame = engine.execute_sql(
        "SELECT UPPER(name) AS u, SUM(v) AS s FROM input GROUP BY u HAVING SUM(v) > 2 ORDER BY u",
    )?;
    let keys: Vec<Option<&str>> = frame.column("u")?.str()?.iter().collect();
    let sums: Vec<i64> = frame.column("s")?.i64()?.into_no_null_iter().collect();
    assert_eq!(keys, [Some("A"), Some("B"), Some("C")]);
    assert_eq!(sums, [3, 3, 4]);
    Ok(())
}

#[test]
fn a_from_column_of_the_same_name_wins_over_the_alias() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    // `v` is an input column, so this groups by input `v` and `name` is not a key.
    let error = engine
        .execute_sql("SELECT name AS v, SUM(v) AS s FROM input GROUP BY v")
        .expect_err("name is not grouped");
    assert!(error.to_string().contains("is not a GROUP BY key"), "{error}");
    Ok(())
}
