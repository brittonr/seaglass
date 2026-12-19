use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn like_any_and_all_test_each_pattern() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("id" => [1_i64, 2, 3, 4], "s" => [Some("xa"), Some("ya"), Some("Za"), None])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let ids = |sql: &str| -> Result<Vec<i64>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.column("id")?.i64()?.into_no_null_iter().collect())
    };
    assert_eq!(ids("SELECT id FROM t WHERE s LIKE ANY ('x%', 'z%') ORDER BY id")?, [1]);
    assert_eq!(ids("SELECT id FROM t WHERE s ILIKE ANY (ARRAY['x%', 'z%']) ORDER BY id")?, [1, 3]);
    assert_eq!(ids("SELECT id FROM t WHERE s LIKE ALL ('%a', 'y%') ORDER BY id")?, [2]);
    // NOT applies to each pattern: not matching at least one of them.
    assert_eq!(ids("SELECT id FROM t WHERE s NOT LIKE ANY ('x%', '%a') ORDER BY id")?, [2, 3]);
    Ok(())
}
