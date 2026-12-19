use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn select_unnest_expands_a_list_into_rows() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("id" => [1_i64, 2, 3], "s" => [Some("a,b"), Some("c"), None])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql("SELECT id, UNNEST(SPLIT(s, ',')) AS part FROM t ORDER BY id")?;
    // The NULL list contributes no row.
    assert_eq!(result.column("id")?.i64()?.into_no_null_iter().collect::<Vec<_>>(), [1, 1, 2]);
    assert_eq!(result.column("part")?.str()?.iter().collect::<Vec<_>>(), [Some("a"), Some("b"), Some("c")]);
    let named = engine.execute_sql("SELECT UNNEST([1, 2]) FROM t WHERE id = 1")?;
    assert_eq!(named.get_column_names(), ["unnest"]);
    assert_eq!(named.height(), 2);
    for (sql, expected) in [
        ("SELECT DISTINCT UNNEST(SPLIT(s, ',')) FROM t", "cannot be combined with DISTINCT"),
        ("SELECT UNNEST(SPLIT(s, ',')), UNNEST(SPLIT(s, ',')) AS b FROM t", "supports one UNNEST"),
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains(expected), "{sql}: {error}");
    }
    Ok(())
}
