use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn md5_and_sha256_return_lowercase_hex_digests() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("s" => [Some("abc"), None], "n" => [Some(1_i64), Some(2)])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql("SELECT MD5(s) AS m, SHA1(s) AS s1, SHA256(s) AS h, MD5(n) AS mn FROM t")?;
    let text = |name: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.str()?.iter().map(|value| value.map(str::to_string)).collect())
    };
    // Published test vectors for "abc"; NULL stays NULL.
    assert_eq!(text("m")?, [Some("900150983cd24fb0d6963f7d28e17f72".into()), None]);
    assert_eq!(text("s1")?, [Some("a9993e364706816aba3e25717850c26c9cd0d89d".into()), None]);
    assert_eq!(text("h")?, [Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into()), None]);
    // A number hashes its text form: MD5('1').
    assert_eq!(text("mn")?.first().cloned().flatten().as_deref(), Some("c4ca4238a0b923820dcc509a6f75849b"));
    Ok(())
}

#[test]
fn hash_accepts_binary_values() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT HASH(BLOB 'abc') AS binary_hash, HASH('abc') AS text_hash")?;
    assert_eq!(
        result.column("binary_hash")?.u64()?.get(0),
        result.column("text_hash")?.u64()?.get(0)
    );
    Ok(())
}

#[test]
fn md5_number_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("s" => ["abc", ""])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql("SELECT MD5_NUMBER(s) AS n FROM t")?;
    let numbers = result.column("n")?.u128()?;
    assert_eq!(numbers.get(0), Some(152195979970564155685860391459828531600_u128));
    assert_eq!(numbers.get(1), Some(167830467844043968176572005485231480276_u128));
    let binary = engine.execute_sql("SELECT MD5_NUMBER(BLOB 'abc') AS n")?;
    assert_eq!(binary.column("n")?.u128()?.get(0), Some(152195979970564155685860391459828531600_u128));
    Ok(())
}
