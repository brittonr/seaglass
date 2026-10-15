#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::underscore_in_module_filename,
        tigerstyle::missing_const_fn,
        tigerstyle::ambiguous_params,
        tigerstyle::assertion_density,
        reason = "integration test binary name is cargo-controlled; the test target exercises runtime-only engine APIs and cannot be const; the frame helper's paired name arguments read clearly at their call sites; and fallible Result propagation replaces assertions in comparison helpers"
    )
)]
//! Standard ORDER BY semantics over pre-projection relations.
//!
//! Standard SQL evaluates ORDER BY against the FROM relation extended with
//! SELECT aliases. These tests pin four forms: source columns absent from the
//! projection, qualified `alias.column` references across a JOIN, expressions
//! over unprojected columns, and SELECT alias references. The aggregate-path
//! tests pin that ordering by grouped keys and aliases keeps working while
//! ordering by non-grouped source columns fails with a dedicated unsupported
//! error instead of a column-not-found miss.

use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

const ENGINE_TABLE: &str = "t";
const LEFT_TABLE: &str = "l";
const RIGHT_TABLE: &str = "r";
/// Shared failure fragment from the probe's `unable to find column` signature.
const COLUMN_MISS_SIGNATURE: &str = "unable to find column";

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only engine APIs and cannot be const"
    )
)]
fn int_pair_frame(
    first: &[i64],
    second: &[i64],
    first_name: &str,
    second_name: &str,
) -> Result<DataFrame, Box<dyn std::error::Error>> {
    let first_col = Series::new(first_name.into(), first.to_vec());
    let second_col = Series::new(second_name.into(), second.to_vec());
    let row_count = first.len();
    Ok(DataFrame::new(
        row_count,
        vec![first_col.into_column(), second_col.into_column()],
    )?)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only engine APIs and cannot be const"
    )
)]
fn single_engine() -> Result<seaglass_sql::engine::WasmEngine, Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let frame = int_pair_frame(&[10, 30, 20], &[1, 3, 2], "a", "b")?;
    engine
        .register_table(ENGINE_TABLE, &frame)
        .map_err(|error| format!("register {ENGINE_TABLE}: {error}"))?;
    Ok(engine)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only engine APIs and cannot be const"
    )
)]
fn joined_engine() -> Result<seaglass_sql::engine::WasmEngine, Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let left = int_pair_frame(&[100, 200, 300], &[7, 9, 8], "id", "k")?;
    let right = int_pair_frame(&[7, 8, 9], &[400, 600, 500], "k", "v")?;
    engine
        .register_table(LEFT_TABLE, &left)
        .map_err(|error| format!("register {LEFT_TABLE}: {error}"))?;
    engine
        .register_table(RIGHT_TABLE, &right)
        .map_err(|error| format!("register {RIGHT_TABLE}: {error}"))?;
    Ok(engine)
}

/// Asserts one Int64 result column equals the expected sequence exactly.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "ordered actual-versus-expected pairs read clearly at their call sites"
    )
)]
fn assert_int_column(
    frame: &DataFrame,
    column_name: &str,
    expected: &[i64],
) -> Result<(), Box<dyn std::error::Error>> {
    let cast_column = frame.column(column_name)?.cast(&DataType::Int64)?;
    let found = cast_column.i64()?;
    if found.len() != expected.len() {
        return Err(format!(
            "column '{column_name}' has {} rows, expected {}",
            found.len(),
            expected.len()
        )
        .into());
    }
    for (index, want) in expected.iter().enumerate() {
        let got = found
            .get(index)
            .ok_or_else(|| format!("row {index} missing from '{column_name}'"))?;
        if got != *want {
            return Err(
                format!("column '{column_name}' row {index}: got {got}, expected {want}").into(),
            );
        }
    }
    Ok(())
}

// --- Plain path: ORDER BY resolves against the pre-projection relation ---

#[test]
fn plain_source_column_not_in_projection_orders_rows() -> Result<(), Box<dyn std::error::Error>> {
    let engine = single_engine()?;
    let frame = engine.execute_sql("select a from t order by b desc")?;
    // b desc is 3,2,1 so projected a is 30,20,10.
    assert_int_column(&frame, "a", &[30, 20, 10])
}

#[test]
fn plain_qualified_reference_across_join_orders_rows() -> Result<(), Box<dyn std::error::Error>> {
    let engine = joined_engine()?;
    let sql = "select t1.id from l as t1 join r as t2 on t1.k = t2.k order by t2.v desc";
    let frame = engine.execute_sql(sql)?;
    // v desc pairs: id300(v=600), id200(v=500), id100(v=400).
    assert_int_column(&frame, "t1.id", &[300, 200, 100])
}

#[test]
fn plain_expression_over_unprojected_columns_orders_rows() -> Result<(), Box<dyn std::error::Error>>
{
    let engine = single_engine()?;
    let frame = engine.execute_sql("select a from t order by b * 10 + a asc")?;
    // keys: (1,10)->10+... compute: b*10+a = 11,32,23 so asc order a=10,20,30.
    assert_int_column(&frame, "a", &[10, 20, 30])
}

#[test]
fn select_alias_order_reference_resolves() -> Result<(), Box<dyn std::error::Error>> {
    let engine = single_engine()?;
    let sql = "select a, b * 10 as keyed from t order by keyed desc";
    let frame = engine.execute_sql(sql)?;
    assert_int_column(&frame, "keyed", &[30, 20, 10])
}

#[test]
fn limit_interacts_with_preprojection_ordering() -> Result<(), Box<dyn std::error::Error>> {
    let engine = single_engine()?;
    let sql = "select a from t order by b asc limit 2";
    let frame = engine.execute_sql(sql)?;
    assert_int_column(&frame, "a", &[10, 20])
}

// --- Aggregate path: grouped keys and aliases keep working ---

#[test]
fn aggregate_order_by_group_key_still_works() -> Result<(), Box<dyn std::error::Error>> {
    let engine = single_engine()?;
    let sql = "select b, count(*) as n from t group by b order by b desc";
    let frame = engine.execute_sql(sql)?;
    assert_int_column(&frame, "b", &[3, 2, 1])
}

#[test]
fn aggregate_order_by_alias_still_works() -> Result<(), Box<dyn std::error::Error>> {
    let engine = single_engine()?;
    let sql = "select b, count(*) as n from t group by b order by n desc";
    let frame = engine.execute_sql(sql)?;
    assert_int_column(&frame, "n", &[1, 1, 1])
}

// --- Aggregate path: non-grouped source columns fail with a dedicated error ---

#[test]
fn aggregate_order_by_non_grouped_column_is_dedicated_error(
) -> Result<(), Box<dyn std::error::Error>> {
    let engine = single_engine()?;
    let sql = "select b, count(*) as n from t group by b order by a";
    let error = engine
        .execute_sql(sql)
        .err()
        .ok_or("non-grouped ORDER BY must fail")?;
    let rendered = format!("{error}");
    assert!(
        rendered.contains("ORDER BY"),
        "expected dedicated aggregate ORDER BY rejection, got: {rendered}"
    );
    assert!(
        !rendered.contains(COLUMN_MISS_SIGNATURE),
        "must not surface as a bare column miss, got: {rendered}"
    );
    Ok(())
}
