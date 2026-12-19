use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn decimal_casts_are_exact_fixed_point() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("s" => ["10.10", "0.20", "3"], "g" => ["a", "a", "b"])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT CAST(s AS DECIMAL(10, 2)) AS d, CAST(s AS NUMERIC) AS n, CAST(s AS DECIMAL(10, 2)) * 3 AS tripled FROM t",
    )?;
    assert_eq!(result.column("d")?.dtype(), &DataType::Decimal(10, 2));
    // A bare DECIMAL/NUMERIC is DuckDB's DECIMAL(18, 3).
    assert_eq!(result.column("n")?.dtype(), &DataType::Decimal(18, 3));
    let text = |name: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        let column = result.column(name)?.cast(&DataType::String)?;
        Ok(column.str()?.iter().map(|value| value.map(str::to_string)).collect())
    };
    assert_eq!(text("tripled")?, [Some("30.30".into()), Some("0.60".into()), Some("9.00".into())]);
    let totals = engine.execute_sql("SELECT g, SUM(CAST(s AS DECIMAL(10, 2))) AS total FROM t GROUP BY g ORDER BY g")?;
    let totals: Vec<Option<String>> =
        totals.column("total")?.cast(&DataType::String)?.str()?.iter().map(|value| value.map(str::to_string)).collect();
    assert_eq!(totals, [Some("10.30".into()), Some("3.00".into())]);
    // Exact decimal arithmetic: 0.1 + 0.2 is 0.3.
    let exact = engine.execute_sql(
        "SELECT CAST('0.1' AS DECIMAL(5, 2)) + CAST('0.2' AS DECIMAL(5, 2)) = CAST('0.3' AS DECIMAL(5, 2)) AS same",
    )?;
    assert_eq!(exact.column("same")?.bool()?.get(0), Some(true));
    let error = engine.execute_sql("SELECT CAST(s AS DECIMAL(40, 2)) FROM t").expect_err("precision");
    assert!(error.to_string().contains("precision must be 1 through 38"), "{error}");
    Ok(())
}

#[test]
fn decimal_division_returns_double_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (sql, expected) in [
        ("SELECT CAST(1 AS DECIMAL(5,2)) / CAST(3 AS DECIMAL(5,2)) AS a", 1.0_f64 / 3.0),
        ("SELECT CAST(10 AS DECIMAL(5,2)) / CAST(4 AS DECIMAL(5,2)) AS a", 2.5),
        ("SELECT CAST(1 AS DECIMAL(5,2)) / 2 AS a", 0.5),
        ("SELECT 2 / CAST(3 AS DECIMAL(5,2)) AS a", 2.0 / 3.0),
    ] {
        let ours = engine.execute_sql(sql)?;
        assert_eq!(
            ours.column("a")?.dtype(),
            &DataType::Float64,
            "decimal division is Double: {sql}"
        );
        let value = ours.column("a")?.f64()?.get(0);
        let theirs: Option<f64> = duck.query_row(sql, [], |row| row.get(0))?;
        assert_eq!(value, theirs, "{sql}");
        assert_eq!(value, Some(expected), "{sql}");
    }
    // The dispatch is by run-time type, so a DECIMAL column reached through a subquery
    // divides as Double too.
    let column = engine.execute_sql(
        "SELECT a / 3 AS a FROM (SELECT CAST(1.25 AS DECIMAL(5,2)) AS a) t",
    )?;
    assert_eq!(column.column("a")?.dtype(), &DataType::Float64);
    assert_eq!(
        column.column("a")?.f64()?.get(0),
        Some(1.25_f64 / 3.0),
        "decimal column division"
    );
    // Integer division keeps its documented floor semantics.
    let integers = engine.execute_sql("SELECT 7 / 2 AS a")?;
    assert_eq!(integers.column("a")?.cast(&DataType::Int64)?.i64()?.get(0), Some(3));
    // Polars has no decimal remainder; refuse it instead of returning a wrong value.
    let message = engine
        .execute_sql("SELECT CAST(1.1 AS DECIMAL(5,2)) % CAST(0.4 AS DECIMAL(5,2)) AS a")
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("remainder"), "{message}");
    Ok(())
}

#[test]
fn decimal_set_operations_widen_instead_of_truncating() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let text = |sql: &str| -> Result<(DataType, Vec<Option<String>>), Box<dyn std::error::Error>> {
        let frame = engine.execute_sql(sql)?;
        let dtype = frame.column("a")?.dtype().clone();
        let values = frame.column("a")?.cast(&DataType::String)?.str()?.iter().map(|value| value.map(str::to_string)).collect();
        Ok((dtype, values))
    };
    // Decimal scales widen to the larger scale, keeping both values exact.
    let (dtype, values) = text(
        "SELECT CAST(1 AS DECIMAL(5,2)) AS a UNION ALL SELECT CAST(2 AS DECIMAL(10,3))",
    )?;
    assert_eq!(dtype, DataType::Decimal(10, 3));
    assert_eq!(values, [Some("1.000".into()), Some("2.000".into())]);
    let theirs: Vec<Option<String>> = duck
        .prepare(
            "SELECT CAST(a AS VARCHAR) FROM ( \
                 SELECT CAST(1 AS DECIMAL(5,2)) AS a \
                 UNION ALL SELECT CAST(2 AS DECIMAL(10,3)) \
             ) AS u",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    assert_eq!(values, theirs);

    // An integer branch grows the precision by the integer's digit width.
    let (dtype, values) = text("SELECT CAST(1.25 AS DECIMAL(5,2)) AS a UNION ALL SELECT 2")?;
    assert_eq!(dtype, DataType::Decimal(12, 2));
    assert_eq!(values, [Some("1.25".into()), Some("2.00".into())]);

    // A float branch wins as Float64.
    let (dtype, _values) = text(
        "SELECT CAST(1.25 AS DECIMAL(5,2)) AS a UNION ALL SELECT CAST(2.5 AS DOUBLE)",
    )?;
    assert_eq!(dtype, DataType::Float64);

    // Boolean reads as 1/0, both as a cast and in a set operation either way round.
    let (dtype, values) = text("SELECT CAST(TRUE AS DECIMAL(5,2)) AS a")?;
    assert_eq!(dtype, DataType::Decimal(5, 2));
    assert_eq!(values, [Some("1.00".into())]);
    let (_dtype, values) = text("SELECT CAST(1.25 AS DECIMAL(5,2)) AS a UNION ALL SELECT FALSE")?;
    assert_eq!(values, [Some("1.25".into()), Some("0.00".into())]);
    let (_dtype, values) = text("SELECT TRUE AS a UNION ALL SELECT CAST(1 AS DECIMAL(5,2))")?;
    assert_eq!(values, [Some("1.00".into()), Some("1.00".into())]);
    Ok(())
}
