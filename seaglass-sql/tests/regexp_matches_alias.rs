use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn regexp_matches_is_regexp_like() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("s" => [Some("World"), Some("word"), None])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql("SELECT REGEXP_MATCHES(s, '^W') AS a, REGEXP_LIKE(s, '^W') AS b FROM t")?;
    let flags = |name: &str| -> Result<Vec<Option<bool>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.bool()?.iter().collect())
    };
    assert_eq!(flags("a")?, [Some(true), Some(false), None]);
    assert_eq!(flags("a")?, flags("b")?);
    Ok(())
}
