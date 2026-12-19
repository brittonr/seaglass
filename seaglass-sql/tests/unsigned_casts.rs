use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn unsigned_type_aliases_preserve_width_and_text_range() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    for (alias, dtype, maximum) in [
        ("utinyint", DataType::UInt8, u64::from(u8::MAX)),
        ("UsMaLlInT", DataType::UInt16, u64::from(u16::MAX)),
        ("TINYINT UNSIGNED", DataType::UInt8, u64::from(u8::MAX)),
        ("SMALLINT UNSIGNED", DataType::UInt16, u64::from(u16::MAX)),
        ("UINTEGER", DataType::UInt32, u64::from(u32::MAX)),
    ] {
        let maximum_text = maximum.to_string();
        let overflow_text = (maximum + 1).to_string();
        let input = polars::df!("value" => [Some("0"), Some(maximum_text.as_str()), Some(overflow_text.as_str()), Some("-1"), None])?;
        engine.register_table("unsigned_cast_input", &input)?;
        let result = engine.execute_sql(&format!("SELECT CAST(value AS {alias}) AS v FROM unsigned_cast_input"))?;
        let column = result.column("v")?;
        assert_eq!(column.dtype(), &dtype, "{alias}");
        let widened = column.cast(&DataType::UInt64)?;
        assert_eq!(widened.u64()?.iter().collect::<Vec<_>>(), vec![Some(0), Some(maximum), None, None, None], "{alias}");
    }
    Ok(())
}
