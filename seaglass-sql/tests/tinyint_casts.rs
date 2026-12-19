use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn tinyint_casts_preserve_signed_width_and_text_boundaries() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let input = polars::df!("value" => [Some("-129"), Some("-128"), Some("127"), Some("128"), None])?;
    engine.register_table("tinyint_inputs", &input)?;
    let result = engine.execute_sql("SELECT CAST(value AS TINYINT) AS v FROM tinyint_inputs")?;
    let column = result.column("v")?;
    assert_eq!(column.dtype(), &DataType::Int8);
    let widened = column.cast(&DataType::Int64)?;
    assert_eq!(widened.i64()?.iter().collect::<Vec<_>>(), vec![None, Some(-128), Some(127), None, None]);

    let literals = engine.execute_sql("SELECT CAST(127 AS TINYINT) AS positive, CAST(-128 AS TINYINT) AS negative")?;
    assert_eq!(literals.column("positive")?.dtype(), &DataType::Int8);
    assert_eq!(literals.column("positive")?.i8()?.get(0), Some(127));
    assert_eq!(literals.column("negative")?.dtype(), &DataType::Int8);
    assert_eq!(literals.column("negative")?.i8()?.get(0), Some(-128));
    Ok(())
}
