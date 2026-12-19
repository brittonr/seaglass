use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn columns_selects_every_matching_column() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("id" => [1_i64], "sales_q1" => [2_i64], "sales_q2" => [3_i64], "name" => ["a"])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let names = |sql: &str| -> Result<Vec<String>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.get_column_names().iter().map(|name| name.to_string()).collect())
    };
    assert_eq!(names("SELECT id, COLUMNS('^sales_') FROM t")?, ["id", "sales_q1", "sales_q2"]);
    // An aliased relation's qualified names still match on the bare column name.
    assert_eq!(names("SELECT COLUMNS('^name$') FROM t AS u")?, ["u.name"]);
    for (sql, expected) in [
        ("SELECT COLUMNS('nomatch') FROM t", "matches no column"),
        ("SELECT COLUMNS('(') FROM t", "not a valid regex"),
        ("SELECT COLUMNS(id) FROM t", "one quoted regular expression"),
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains(expected), "{sql}: {error}");
    }
    Ok(())
}
