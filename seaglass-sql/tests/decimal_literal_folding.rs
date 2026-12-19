use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn decimal_literal_arithmetic_is_exact() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("x" => [0.04_f64, 0.05, 0.06, 0.07, 0.08])?)?;
    // TPC-H q6's bound: in f64, 0.06 + 0.01 is 0.06999999999999999 and drops 0.07.
    let kept = engine.execute_sql("SELECT x FROM t WHERE x BETWEEN 0.06 - 0.01 AND 0.06 + 0.01")?;
    assert_eq!(kept.column("x")?.f64()?.iter().collect::<Vec<_>>(), [Some(0.05), Some(0.06), Some(0.07)]);
    let values = engine.execute_sql("SELECT 0.1 + 0.2 AS a, -(0.1) * 3 AS b, 1.5 - 2 AS c, 7 - 2 AS d")?;
    assert_eq!(values.column("a")?.f64()?.get(0), Some(0.3));
    assert_eq!(values.column("b")?.f64()?.get(0), Some(-0.3));
    assert_eq!(values.column("c")?.f64()?.get(0), Some(-0.5));
    // Integer arithmetic keeps its integer type.
    assert_eq!(values.column("d")?.get(0)?.extract::<i64>(), Some(5));
    assert!(values.column("d")?.dtype().is_integer());
    Ok(())
}

#[test]
fn division_by_a_scalar_is_correctly_rounded() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    // NULLs push Polars onto its `x * (1 / d)` kernel, which is one ulp off for 7 / 3.
    engine.register_table("t", &df!("x" => [Some(7.0_f64), None, Some(-7.0)], "n" => [Some(7_i64), None, Some(-7)])?)?;
    let result = engine.execute_sql("SELECT x / 3 AS a, x / (1 + 2) AS b, n / 3.0 AS c, n / 3 AS d FROM t")?;
    let exact = 7.0_f64 / 3.0;
    for name in ["a", "b", "c"] {
        assert_eq!(result.column(name)?.f64()?.iter().collect::<Vec<_>>(), [Some(exact), None, Some(-exact)], "{name}");
    }
    // Integer division keeps its floor semantics.
    assert_eq!(result.column("d")?.i64()?.iter().collect::<Vec<_>>(), [Some(2), None, Some(-3)]);
    Ok(())
}

#[test]
fn format_writes_floats_in_full() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("x" => [123_456_789.123_456_79_f64, 1e10])?)?;
    let result = engine.execute_sql("SELECT FORMAT('{}', x) AS f, CAST(x AS VARCHAR) AS c FROM t")?;
    assert_eq!(result.column("f")?.str()?.iter().collect::<Vec<_>>(), [Some("123456789.12345679"), Some("10000000000.0")]);
    assert_eq!(result.column("f")?.str()?.iter().collect::<Vec<_>>(), result.column("c")?.str()?.iter().collect::<Vec<_>>());
    Ok(())
}
