use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn base64_url_and_jaro_winkler_functions() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("s" => [Some("héllo world"), None], "b" => [Some("aGk="), Some("bad!")])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let first = |sql: &str| -> Result<Option<String>, Box<dyn std::error::Error>> {
        let result = engine.execute_sql(sql)?;
        Ok(result.columns()[0].cast(&DataType::String)?.str()?.get(0).map(str::to_string))
    };
    assert_eq!(first("SELECT TO_BASE64(s) FROM t")?.as_deref(), Some("aMOpbGxvIHdvcmxk"));
    assert_eq!(first("SELECT FROM_BASE64(TO_BASE64(s)) FROM t")?.as_deref(), Some("héllo world"));
    assert_eq!(first("SELECT URL_ENCODE(s) FROM t")?.as_deref(), Some("h%C3%A9llo%20world"));
    assert_eq!(first("SELECT URL_DECODE(URL_ENCODE(s)) FROM t")?.as_deref(), Some("héllo world"));
    let nulls = engine.execute_sql("SELECT TO_BASE64(s) AS e FROM t")?;
    assert_eq!(nulls.column("e")?.null_count(), 1);
    let similarity = engine.execute_sql("SELECT JARO_WINKLER_SIMILARITY('martha', 'marhta') AS j")?;
    let score = similarity.column("j")?.f64()?.get(0).ok_or("score")?;
    assert!((score - 0.961_111).abs() < 1e-5, "{score}");
    let error = engine.execute_sql("SELECT FROM_BASE64(b) FROM t").expect_err("invalid base64");
    assert!(error.to_string().contains("cannot decode 'bad!'"), "{error}");
    Ok(())
}
