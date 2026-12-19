use seaglass_sql::engine::SqlEngine;

#[test]
fn printf_nonfinite_padding_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let duck = duckdb::Connection::open_in_memory()?;
    for (value, spelling) in [(f64::INFINITY, "Infinity"), (f64::NEG_INFINITY, "-Infinity"), (f64::NAN, "NaN")] {
        engine.register_table("nonfinite_printf_inputs", &polars::df!("n" => [value])?)?;
        for format in ["%f", "%e", "%g", "%010.2f", "%+010.2e", "%-010.2g"] {
            let expected: String = duck.query_row(&format!("SELECT PRINTF('{format}', CAST('{spelling}' AS DOUBLE))"), [], |row| row.get(0))?;
            let result = engine.execute_sql(&format!("SELECT PRINTF('{format}', n) AS v FROM nonfinite_printf_inputs"))?;
            assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{spelling} {format}");
        }
    }
    Ok(())
}

#[test]
fn printf_alternate_float_formats_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let duck = duckdb::Connection::open_in_memory()?;
    for value in [-0.0_f64, 0.0, 0.00001, 0.01, 0.099999999, 0.1, 0.100000001, 0.5, 0.6, 0.999999, 1.2, 100.0, 999.999, f64::INFINITY, f64::NAN] {
        engine.register_table("alternate_printf_inputs", &polars::df!("n" => [value])?)?;
        for format in ["%#.0e", "%#g", "%#.3g", "%#.1g", "%#.18g"] {
            let expected: String = duck.query_row(&format!("SELECT PRINTF('{format}', CAST('{value}' AS DOUBLE))"), [], |row| row.get(0))?;
            let result = engine.execute_sql(&format!("SELECT PRINTF('{format}', n) AS v FROM alternate_printf_inputs"))?;
            assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{value} {format}");
        }
    }
    Ok(())
}

#[test]
fn alternate_fixed_rounding_keeps_one_decimal_point() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    for (value, expected) in [
        (0.0_f64, "0."), (-0.0, "-0."), (f64::from_bits(1), "0."),
        (1e-10, "0."), (0.01, "0."), (0.05, "0."), (-0.05, "-0."),
        (0.0999, "0."), (0.1, "0."), (0.5, "0."), (-0.5, "-0."),
        (0.6, "1."), (1.2, "1."), (1.5, "2."), (2.5, "2."), (100.0, "100."),
    ] {
        engine.register_table("alternate_fixed_inputs", &polars::df!("n" => [value], "n32" => [value as f32])?)?;
        let result = engine.execute_sql(
            "SELECT PRINTF('%#.0f', n) AS p, FORMAT('{:#.0f}', n) AS f, \
             PRINTF('%#.0f', n32) AS p32, FORMAT('{:#.0f}', n32) AS f32, \
             PRINTF('%.0f', n) AS plain_p, FORMAT('{:.0f}', n) AS plain_f, \
             PRINTF('%.0f', n32) AS plain_p32, FORMAT('{:.0f}', n32) AS plain_f32 \
             FROM alternate_fixed_inputs",
        )?;
        for name in ["p", "f", "p32", "f32"] {
            assert_eq!(result.column(name)?.str()?.get(0), Some(expected), "{value} {name}");
        }
        let plain = expected.strip_suffix('.').unwrap_or(expected);
        for name in ["plain_p", "plain_f", "plain_p32", "plain_f32"] {
            assert_eq!(result.column(name)?.str()?.get(0), Some(plain), "{value} {name}");
        }
    }
    Ok(())
}

#[test]
fn alternate_fixed_flags_and_nonfinite_values() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    for (printf, format, value, expected) in [
        ("%#+08.0f", "{:+#08.0f}", 0.05_f64, "+000000."),
        ("%#8.0f", "{:#8.0f}", -0.05, "     -0."),
        ("%-#8.0f", "{:<#8.0f}", 0.05, "0.      "),
        ("%#.2f", "{:#.2f}", 0.05, "0.05"),
        ("%#.0f", "{:#.0f}", f64::INFINITY, "inf"),
        ("%#.0f", "{:#.0f}", f64::NEG_INFINITY, "-inf"),
        ("%#.0f", "{:#.0f}", f64::NAN, "nan"),
        ("%#+08.0f", "{:+#08.0f}", f64::INFINITY, "+inf0000"),
    ] {
        engine.register_table("alternate_fixed_flags", &polars::df!("n" => [value])?)?;
        let result = engine.execute_sql(&format!(
            "SELECT PRINTF('{printf}', n) AS p, FORMAT('{format}', n) AS f FROM alternate_fixed_flags",
        ))?;
        for name in ["p", "f"] {
            assert_eq!(result.column(name)?.str()?.get(0), Some(expected), "{value} {printf} {format} {name}");
        }
    }
    Ok(())
}
