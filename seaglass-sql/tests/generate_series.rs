use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn generate_series_builds_an_inclusive_integer_table() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("id" => [1_i64, 3])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let ints = |sql: &str, column: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.column(column)?.i64()?.iter().collect())
    };
    assert_eq!(ints("SELECT * FROM generate_series(1, 3)", "generate_series")?, [Some(1), Some(2), Some(3)]);
    assert_eq!(ints("SELECT n FROM generate_series(10, 0, -5) AS g(n)", "n")?, [Some(10), Some(5), Some(0)]);
    assert!(ints("SELECT * FROM generate_series(3, 1)", "generate_series")?.is_empty());
    // Filling gaps: every number, with the matching row where one exists.
    assert_eq!(
        ints("SELECT g.n, t.id FROM generate_series(1, 4) AS g(n) LEFT JOIN t ON t.id = g.n ORDER BY g.n", "id")?,
        [Some(1), None, Some(3), None]
    );
    for (sql, expected) in [
        ("SELECT * FROM generate_series(1, 3, 0)", "step cannot be zero"),
        ("SELECT * FROM generate_series(1, 100000000)", "at most 10000000"),
        ("SELECT * FROM generate_series(1, id)", "integer literals"),
        ("SELECT * FROM nosuch(1)", "unsupported table function"),
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains(expected), "{sql}: {error}");
    }
    Ok(())
}
