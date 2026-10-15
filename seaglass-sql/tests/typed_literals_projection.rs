#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::underscore_in_module_filename,
        reason = "integration test binary name is cargo-controlled"
    )
)]
//! Regression tests for typed datetime literals and SELECT projection order.
//!
//! Both gaps were surfaced by the TPC-H correctness rail: `DATE 'x'` syntax
//! was rejected by the translator, and GROUP BY queries that mix plain
//! columns with aggregates returned columns in GROUP BY order instead of
//! SELECT order.

use polars::prelude::IntoLazy;
use seaglass_sql::engine::SqlEngine;

fn sample_engine() -> Result<
    (
        Box<dyn seaglass_sql::engine::SqlEngine>,
        polars::prelude::DataFrame,
    ),
    Box<dyn std::error::Error>,
> {
    let engine = seaglass_sql::engine::create_engine();
    let frame = polars::df!(
        "d" => [19_736_i32, 19_737_i32],
        "n" => [10_i64, 20_i64]
    )
    .map_err(|error| format!("frame: {error}"))?;
    let typed = frame
        .clone()
        .lazy()
        .with_column(polars::prelude::col("d").cast(polars::prelude::DataType::Date))
        .collect()
        .map_err(|error| format!("date cast: {error}"))?;
    Ok((Box::new(engine), typed))
}

#[test]
fn date_literal_compares_against_date_column() -> Result<(), Box<dyn std::error::Error>> {
    let (mut engine, events) = sample_engine()?;
    engine.register_table("events", &events)?;
    let result =
        engine.execute_sql("select n from events where d >= DATE '2024-01-15' order by n")?;
    assert_eq!(result.height(), 1, "only the 2024-01-15 row survives");
    let row = result
        .get_row(0)
        .map_err(|error| format!("first row: {error}"))?;
    assert_eq!(format!("{}", row.0[0]), "20", "surviving row is n=20");
    Ok(())
}

#[test]
fn timestamp_literal_translates_to_datetime() -> Result<(), Box<dyn std::error::Error>> {
    let (mut engine, events) = sample_engine()?;
    engine.register_table("events", &events)?;
    let result =
        engine.execute_sql("select TIMESTAMP '2024-01-15 10:30:00' as v from events limit 1")?;
    assert_eq!(result.height(), 1);
    let dtype = result
        .column("v")
        .map_err(|error| format!("v column: {error}"))?
        .dtype()
        .clone();
    assert!(
        matches!(dtype, polars::prelude::DataType::Datetime(_, _)),
        "TIMESTAMP literal must carry Datetime dtype, got {dtype:?}"
    );
    Ok(())
}

#[test]
fn unsupported_typed_literal_fails_closed() -> Result<(), Box<dyn std::error::Error>> {
    let (mut engine, events) = sample_engine()?;
    engine.register_table("events", &events)?;
    let result = engine.execute_sql("select TIME '10:30:00' as v from events limit 1");
    match result {
        Err(error) => {
            assert!(
                error.to_string().contains("TIME"),
                "error must name the unsupported type: {error}"
            );
            Ok(())
        }
        Ok(_) => Err("TIME literal must fail closed but the query succeeded".into()),
    }
}

#[test]
fn grouped_query_preserves_select_order() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let frame = polars::df!(
        "k" => [1_i64, 1, 2],
        "v" => [10_i64, 20, 30],
        "flag" => ["a", "a", "b"]
    )
    .map_err(|error| format!("frame: {error}"))?;
    engine.register_table("t", &frame)?;
    let result = engine
        .execute_sql("select k, sum(v) as total, flag from t group by k, flag order by k, flag")?;
    assert_eq!(result.height(), 2, "two grouped rows are expected");
    assert_eq!(result.width(), 3, "three SELECT columns are expected");
    let names: Vec<String> = result
        .get_column_names()
        .iter()
        .map(|name| name.to_string())
        .collect();
    assert_eq!(
        names,
        vec!["k".to_string(), "total".to_string(), "flag".to_string()],
        "result columns must follow SELECT order, not GROUP BY order"
    );
    Ok(())
}
