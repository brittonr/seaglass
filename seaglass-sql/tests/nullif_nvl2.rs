use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn nullif_compares_in_a_common_type_and_nvl2_picks_by_nullness() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("n" => [Some(1_i64), Some(2), None], "s" => [Some("2"), Some("x"), None])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let first = |sql: &str| -> Result<Series, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.columns()[0].as_materialized_series().clone())
    };
    // An integer beside a float returns the float type.
    assert_eq!(first("SELECT NULLIF(1, 1.2) AS v")?.dtype(), &DataType::Float64);
    // Text beside a number is read as that number: '2' equals 2.
    assert_eq!(first("SELECT NULLIF('2', 2) AS v")?.null_count(), 1);
    assert_eq!(first("SELECT NULLIF(2, '1') AS v")?.i32()?.get(0), Some(2));
    assert_eq!(first("SELECT NULLIF(n, 2) AS v FROM t")?.i64()?.iter().collect::<Vec<_>>(), [Some(1), None, None]);
    assert!(engine.execute_sql("SELECT NULLIF(2, 'a')").is_err(), "text that is not a number fails");
    let picked = first("SELECT NVL2(n, 'set', 'missing') AS v FROM t")?;
    assert_eq!(picked.str()?.iter().collect::<Vec<_>>(), [Some("set"), Some("set"), Some("missing")]);
    assert_eq!(first("SELECT NVL2(NULL, 2, 3) AS v")?.cast(&DataType::Int64)?.i64()?.get(0), Some(3));
    Ok(())
}

#[test]
fn arrow_cast_maps_arrow_type_names() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("s" => ["7"])?)?;
    let result = engine.execute_sql(
        "SELECT ARROW_CAST(s, 'Int32') AS i, ARROW_CAST(s, 'Utf8View') AS v, ARROW_CAST(s, 'Dictionary(Int32, Utf8)') AS d FROM t",
    )?;
    assert_eq!(result.column("i")?.dtype(), &DataType::Int32);
    assert_eq!(result.column("v")?.dtype(), &DataType::String);
    assert_eq!(result.column("d")?.str()?.get(0), Some("7"));
    let error = engine.execute_sql("SELECT ARROW_CAST(s, 'Decimal128(5, 2)') FROM t").expect_err("unsupported type");
    assert!(error.to_string().contains("ARROW_CAST type 'Decimal128(5, 2)'"), "{error}");
    Ok(())
}
