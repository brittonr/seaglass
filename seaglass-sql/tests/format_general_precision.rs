use seaglass_sql::engine::SqlEngine;

#[test]
fn format_general_precision_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let duck = duckdb::Connection::open_in_memory()?;
    for value in [
        0.0_f64, -0.0, 1.2, -1.2, 100.0, 999.999, -999.999, 0.999999,
        0.0000999999, -0.0000999999, f64::MIN_POSITIVE, f64::from_bits(1),
        f64::MAX, f64::INFINITY, f64::NEG_INFINITY, f64::NAN,
    ] {
        engine.register_table("general_format_inputs", &polars::df!("n" => [value])?)?;
        for format in ["{:.1}", "{:.3}", "{:.6}", "{:.17}", "{:12.3}", "{:+012.3}", "{:,.3}"] {
            let expected: String = duck.query_row(&format!("SELECT FORMAT('{format}', CAST('{value}' AS DOUBLE))"), [], |row| row.get(0))?;
            let result = engine.execute_sql(&format!("SELECT FORMAT('{format}', n) AS v FROM general_format_inputs"))?;
            assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{value} {format}");
        }
    }
    Ok(())
}

#[test]
fn format_default_fixed_precision_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let duck = duckdb::Connection::open_in_memory()?;
    for value in [
        0.0_f64, -0.0, 1.2, -1.2, 1e-10, 1e20, 9.9999995, 0.0000005,
        f64::MIN_POSITIVE, f64::INFINITY, f64::NEG_INFINITY, f64::NAN,
    ] {
        engine.register_table("fixed_format_inputs", &polars::df!("n" => [value], "n32" => [value as f32])?)?;
        for format in ["{:f}", "{:#f}", "{:12f}", "{:+012f}", "{:,f}", "{:*>14f}"] {
            for (name, dtype, input) in [("n", "DOUBLE", value), ("n32", "FLOAT", f64::from(value as f32))] {
                let expected: String = duck.query_row(
                    &format!("SELECT FORMAT('{format}', CAST('{input}' AS {dtype}))"), [], |row| row.get(0),
                )?;
                let result = engine.execute_sql(&format!("SELECT FORMAT('{format}', {name}) AS v FROM fixed_format_inputs"))?;
                assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{input} {dtype} {format}");
            }
        }
    }
    Ok(())
}

#[test]
fn format_default_fixed_extremes_preserve_exact_digits() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("maximum_fixed_inputs", &polars::df!("n" => [f64::MAX], "n32" => [f32::MAX])?)?;
    let result = engine.execute_sql("SELECT FORMAT('{:f}', n) AS v, FORMAT('{:f}', n32) AS v32 FROM maximum_fixed_inputs")?;
    // Exact integers: Float64 MAX = (2^53 - 1) * 2^971;
    // Float32 MAX = (2^24 - 1) * 2^104. Expected digits come from IEEE bits.
    let expected = concat!(
        "1797693134862315708145274237317043567980705675258449965989174768",
        "0315726078002853876058955863276687817154045895351438246423432132",
        "6889464182768467546703537516986049910576551282076245490090389328",
        "9440758685084551339423045832369032229481658085593321233482747978",
        "26204144723168738177180919299881250404026184124858368.000000",
    );
    assert_eq!(result.column("v")?.str()?.get(0), Some(expected));
    assert_eq!(result.column("v32")?.str()?.get(0), Some("340282346638528859811704183484516925440.000000"));
    Ok(())
}

#[test]
fn format_zero_general_precision_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let duck = duckdb::Connection::open_in_memory()?;
    for value in [
        0.0_f64, -0.0, 0.01, -0.5, 1.2, -1.2, 9.99, 12.3, 100.0, 999.999,
        0.0000999999, 1e-4, 1e-5, 1e15, 9.99e15, 1e16, 1e20,
        f64::MIN_POSITIVE, f64::from_bits(1), f64::MAX,
        f64::INFINITY, f64::NEG_INFINITY, f64::NAN,
    ] {
        engine.register_table("zero_general_inputs", &polars::df!("n" => [value], "n32" => [value as f32])?)?;
        for format in ["{:.0}", "{:#.0}", "{:12.0}", "{:+012.0}", "{:,.0}"] {
            for (name, dtype, input) in [("n", "DOUBLE", value), ("n32", "FLOAT", f64::from(value as f32))] {
                let expected: String = duck.query_row(
                    &format!("SELECT FORMAT('{format}', CAST('{input}' AS {dtype}))"), [], |row| row.get(0),
                ).map_err(|error| format!("{input} {dtype} {format}: {error}"))?;
                let result = engine.execute_sql(&format!("SELECT FORMAT('{format}', {name}) AS v FROM zero_general_inputs"))?;
                assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{input} {dtype} {format}");
            }
        }
    }
    Ok(())
}
