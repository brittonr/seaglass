use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn string_split_aliases_match_split() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("s" => [Some("a,b"), None])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT SPLIT(s, ',') AS a, STRING_SPLIT(s, ',') AS b, STR_SPLIT(s, ',') AS c FROM t",
    )?;
    let first = result.column("a")?.as_materialized_series().clone();
    for alias in ["b", "c"] {
        let other = result.column(alias)?.as_materialized_series().clone().with_name("a".into());
        assert!(first.equals_missing(&other), "{alias}: {other:?}");
    }
    Ok(())
}

#[test]
fn window_functions_without_over_say_to_add_one() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("s" => ["a-b-c"], "n" => [1_i64])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    for sql in ["SELECT RANK() FROM t", "SELECT LAG(n) FROM t", "SELECT ROW_NUMBER() FROM t"] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains("add an OVER clause"), "{sql}: {error}");
    }
    // REGEX_SPLIT_PART is the catalog's spelling of REGEXP_SPLIT_PART.
    let part = engine.execute_sql("SELECT REGEX_SPLIT_PART(s, '-', 2) AS p FROM t")?;
    assert_eq!(part.column("p")?.str()?.get(0), Some("b"));
    Ok(())
}
