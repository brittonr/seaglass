#![deny(unused_must_use)]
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

// --- Set-operation bodies: ORDER BY ordinals name the combined output columns ---

#[test]
fn set_operation_order_by_resolves_ordinals(
) -> Result<(), Box<dyn std::error::Error>> {
    let engine = single_engine()?;
    // `t` holds (a, b) = (10,1), (30,3), (20,2); the union doubles each row. A bare ordinal
    // reached the sort as a constant literal and failed with "sort expressions must ...".
    let by_first = engine.execute_sql(
        "select a from t union all select a from t order by 1",
    )?;
    assert_int_column(&by_first, "a", &[10, 10, 20, 20, 30, 30])?;

    let by_second_desc = engine.execute_sql(
        "select a, b from t union all select a, b from t order by 2 desc limit 3",
    )?;
    assert_int_column(&by_second_desc, "b", &[3, 3, 2])?;

    let error = match engine.execute_sql(
        "select a, b from t union all select a, b from t order by 3",
    ) {
        Ok(_) => return Err("ORDER BY 3 must be refused".into()),
        Err(error) => error.to_string(),
    };
    if !error.contains("ORDER BY position 3 is out of range") {
        return Err(format!("unexpected error: {error}").into());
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
    assert_int_column(&frame, "id", &[300, 200, 100])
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

#[test]
fn ambiguous_bare_order_by_column_names_the_candidates(
) -> Result<(), Box<dyn std::error::Error>> {
    let engine = joined_engine()?;
    let message = engine
        .execute_sql("select * from l as a join r as b on a.k = b.k order by k")
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("Ambiguous column reference 'k'"), "{message}");
    assert!(message.contains("a.k"), "{message}");
    assert!(message.contains("b.k"), "{message}");
    assert!(!message.contains("Resolved plan until failure"), "{message}");
    for sql in [
        "select a.k from l as a join r as b on a.k = b.k where k = 1",
        "select k from l as a join r as b on a.k = b.k",
    ] {
        let message = engine
            .execute_sql(sql)
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        assert!(message.contains("Ambiguous column reference 'k'"), "{sql}: {message}");
        assert!(!message.contains("Resolved plan until failure"), "{sql}: {message}");
    }
    Ok(())
}

#[test]
fn plain_order_by_alias_inside_an_expression_matches_duckdb(
) -> Result<(), Box<dyn std::error::Error>> {
    let engine = single_engine()?;
    // `t` holds a = 10, 30, 20 and b = 1, 3, 2.
    let frame = engine.execute_sql("select a as x, b as y from t order by x + y")?;
    assert_int_column(&frame, "x", &[10, 20, 30])?;
    // No FROM column is named `d`, so the alias expression fills it in.
    let frame = engine.execute_sql("select a * 2 as d from t order by d / 2")?;
    assert_int_column(&frame, "d", &[20, 40, 60])?;
    Ok(())
}

#[test]
fn plain_order_by_prefers_a_from_column_inside_an_expression(
) -> Result<(), Box<dyn std::error::Error>> {
    let engine = single_engine()?;
    // The bare name `a` is the SELECT alias, so the sort is by `-b`: -3, -2, -1.
    let frame = engine.execute_sql("select -b as a from t order by a")?;
    assert_int_column(&frame, "a", &[-3, -2, -1])?;
    // Inside the expression `a` is the FROM column (10, 20, 30), so `-b` reads -1, -2, -3.
    let frame = engine.execute_sql("select -b as a from t order by a + 0")?;
    assert_int_column(&frame, "a", &[-1, -2, -3])?;
    Ok(())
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

// --- LIMIT/OFFSET fuse into the sort plan without changing results ---

const RANKED_TABLE: &str = "ranked";

fn ranked_engine() -> Result<seaglass_sql::engine::WasmEngine, Box<dyn std::error::Error>> {
    let ids: Vec<i64> = (0..12).collect();
    let keys = Series::new(
        "k".into(),
        &[
            Some(3_i64),
            None,
            Some(1),
            Some(3),
            Some(2),
            None,
            Some(1),
            Some(3),
            Some(2),
            Some(1),
            None,
            Some(2),
        ],
    );
    let groups = Series::new("g".into(), &[1_i64, 0, 1, 0, 1, 0, 0, 1, 0, 1, 1, 1]);
    let frame = DataFrame::new(
        ids.len(),
        vec![
            Series::new("id".into(), ids).into_column(),
            keys.into_column(),
            groups.into_column(),
        ],
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine
        .register_table(RANKED_TABLE, &frame)
        .map_err(|error| format!("register {RANKED_TABLE}: {error}"))?;
    Ok(engine)
}

fn int_column_values(
    frame: &DataFrame,
    column_name: &str,
) -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
    let cast_column = frame.column(column_name)?.cast(&DataType::Int64)?;
    Ok(cast_column.i64()?.iter().collect())
}

#[test]
fn stable_order_keeps_tie_order_and_nulls_last() -> Result<(), Box<dyn std::error::Error>> {
    let engine = ranked_engine()?;
    let frame = engine.execute_sql("select id from ranked order by k")?;
    assert_int_column(&frame, "id", &[2, 6, 9, 4, 8, 11, 0, 3, 7, 1, 5, 10])
}

#[test]
fn having_filters_groups_by_their_own_aggregates() -> Result<(), Box<dyn std::error::Error>> {
    // `HAVING` is documented as supported, including an aggregate that is absent from the
    // SELECT list; `plan/having.rs` had no test at any level.
    let engine = ranked_engine()?;
    assert_int_column(
        &engine.execute_sql("select g, count(*) as c from ranked group by g order by g")?,
        "c",
        &[5, 7],
    )?;

    // The projected column alone, filtered by an aggregate it does not name.
    let absent = engine.execute_sql("select g from ranked group by g having count(*) > 5")?;
    assert_int_column(&absent, "g", &[1])?;

    let summed =
        engine.execute_sql("select g, sum(k) as s from ranked group by g having sum(k) > 8")?;
    assert_int_column(&summed, "s", &[12])?;

    assert_eq!(
        engine
            .execute_sql("select g from ranked group by g having count(*) > 7")?
            .height(),
        0,
        "a predicate no group satisfies keeps no rows"
    );
    Ok(())
}

#[test]
fn order_by_limit_offset_matches_full_sort_then_slice() -> Result<(), Box<dyn std::error::Error>> {
    let engine = ranked_engine()?;
    let base_queries = [
        "select id from ranked order by {order}",
        "select id, k, g from ranked union all select id, k, g from ranked order by {order}",
    ];
    let orderings = [
        "k",
        "k desc",
        "k nulls first",
        "k desc nulls last",
        "g desc, k",
    ];
    let windows: [(Option<usize>, i64); 8] = [
        (Some(1), 0),
        (Some(3), 0),
        (Some(4), 2),
        (Some(5), 7),
        (Some(12), 0),
        (Some(20), 3),
        (Some(2), 30),
        (None, 5),
    ];

    for base in base_queries {
        for ordering in orderings {
            let full_sql = base.replace("{order}", ordering);
            let full = engine.execute_sql(&full_sql)?;
            for (limit, offset) in windows {
                let (sql, expected) = match limit {
                    Some(limit) => (
                        format!("{full_sql} limit {limit} offset {offset}"),
                        full.slice(offset, limit),
                    ),
                    None => (
                        format!("{full_sql} offset {offset}"),
                        full.slice(offset, full.height()),
                    ),
                };
                let actual = engine.execute_sql(&sql)?;
                let actual_ids = int_column_values(&actual, "id")?;
                let expected_ids = int_column_values(&expected, "id")?;
                if actual_ids != expected_ids {
                    return Err(
                        format!("{sql}: got {actual_ids:?}, expected {expected_ids:?}").into(),
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn row_constructor_order_by_sorts_lexicographically(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!(
            "a" => [Some(2_i64), Some(1), Some(2), None, Some(1)],
            "b" => [Some(20_i64), Some(30), Some(10), Some(5), None]
        )?,
    )?;
    let pairs = |sql: &str| -> Result<Vec<(Option<i64>, Option<i64>)>, Box<dyn std::error::Error>> {
        let frame = engine.execute_sql(sql)?;
        let a = frame.column("a")?.cast(&DataType::Int64)?;
        let b = frame.column("b")?.cast(&DataType::Int64)?;
        Ok((0..frame.height())
            .map(|row| (a.i64().ok().and_then(|values| values.get(row)), b.i64().ok().and_then(|values| values.get(row))))
            .collect())
    };
    assert_eq!(
        pairs("SELECT a, b FROM t ORDER BY (a, b)")?,
        [(Some(1), Some(30)), (Some(1), None), (Some(2), Some(10)), (Some(2), Some(20)), (None, Some(5))]
    );
    // A NULL field sorts above every value in both directions.
    assert_eq!(
        pairs("SELECT a, b FROM t ORDER BY (a, b) DESC")?,
        [(None, Some(5)), (Some(2), Some(20)), (Some(2), Some(10)), (Some(1), None), (Some(1), Some(30))]
    );
    let ranks = engine.execute_sql(
        "SELECT a, ROW_NUMBER() OVER (ORDER BY (a, b) DESC) AS r FROM t ORDER BY (a, b) DESC",
    )?;
    assert_eq!(
        ranks.column("r")?.cast(&DataType::Int64)?.i64()?.iter().collect::<Vec<_>>(),
        [Some(1), Some(2), Some(3), Some(4), Some(5)]
    );
    Ok(())
}
