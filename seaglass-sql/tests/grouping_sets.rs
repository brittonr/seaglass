//! `GROUP BY ROLLUP`, `CUBE`, and `GROUPING SETS` add subtotal and total rows.

use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

fn engine() -> Result<impl SqlEngine, Box<dyn std::error::Error>> {
    let input = df!("r" => ["n", "n", "s", "s"], "c" => ["x", "y", "x", "x"], "v" => [1_i64, 2, 3, 4])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("input", &input)?;
    Ok(engine)
}

fn text(frame: &DataFrame, column: &str) -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
    Ok(frame.column(column)?.str()?.iter().map(|value| value.map(str::to_string)).collect())
}

fn ints(frame: &DataFrame, column: &str) -> Result<Vec<i64>, Box<dyn std::error::Error>> {
    Ok(frame.column(column)?.i64()?.into_no_null_iter().collect())
}

fn some(values: &[&str]) -> Vec<Option<String>> {
    values.iter().map(|value| (!value.is_empty()).then(|| (*value).to_string())).collect()
}

#[test]
fn rollup_adds_subtotals_and_a_grand_total() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let frame = engine
        .execute_sql("SELECT r, c, SUM(v) AS s FROM input GROUP BY ROLLUP (r, c) ORDER BY r, c")?;
    // An empty string stands for NULL.
    assert_eq!(text(&frame, "r")?, some(&["n", "n", "n", "s", "s", ""]));
    assert_eq!(text(&frame, "c")?, some(&["x", "y", "", "x", "", ""]));
    assert_eq!(ints(&frame, "s")?, [1, 2, 3, 7, 7, 10]);
    Ok(())
}

#[test]
fn fixed_keys_and_having_apply_to_every_level() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let partial = engine
        .execute_sql("SELECT r, c, SUM(v) AS s FROM input GROUP BY r, ROLLUP (c) ORDER BY r, c")?;
    assert_eq!(text(&partial, "r")?, some(&["n", "n", "n", "s", "s"]));
    assert_eq!(ints(&partial, "s")?, [1, 2, 3, 7, 7]);

    let filtered = engine.execute_sql(
        "SELECT r, SUM(v) AS s FROM input GROUP BY ROLLUP (r) HAVING SUM(v) > 3 ORDER BY s",
    )?;
    assert_eq!(text(&filtered, "r")?, some(&["s", ""]));
    assert_eq!(ints(&filtered, "s")?, [7, 10]);
    Ok(())
}

#[test]
fn integer_keys_keep_their_type_in_total_rows() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let frame = engine.execute_sql("SELECT v, COUNT(*) AS n FROM input GROUP BY ROLLUP (v) ORDER BY v")?;
    assert_eq!(frame.column("v")?.dtype(), &DataType::Int64);
    assert_eq!(frame.column("v")?.null_count(), 1);
    assert_eq!(ints(&frame, "n")?, [1, 1, 1, 1, 4]);
    Ok(())
}

#[test]
fn cube_groups_by_every_subset_of_its_keys() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let frame = engine
        .execute_sql("SELECT r, c, SUM(v) AS s FROM input GROUP BY CUBE (r, c) ORDER BY r, c")?;
    assert_eq!(text(&frame, "r")?, some(&["n", "n", "n", "s", "s", "", "", ""]));
    assert_eq!(text(&frame, "c")?, some(&["x", "y", "", "x", "", "x", "y", ""]));
    assert_eq!(ints(&frame, "s")?, [1, 2, 3, 7, 7, 8, 2, 10]);
    Ok(())
}

#[test]
fn grouping_sets_group_by_each_listed_set() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let frame = engine.execute_sql(
        "SELECT r, c, SUM(v) AS s FROM input GROUP BY GROUPING SETS ((r), (c), ()) ORDER BY r, c",
    )?;
    assert_eq!(text(&frame, "r")?, some(&["n", "s", "", "", ""]));
    assert_eq!(text(&frame, "c")?, some(&["", "", "x", "y", ""]));
    assert_eq!(ints(&frame, "s")?, [3, 7, 8, 2, 10]);
    Ok(())
}

#[test]
fn grouping_tells_total_rows_from_null_keys() -> Result<(), Box<dyn std::error::Error>> {
    let input = df!("r" => [Some("n"), Some("n"), None, None], "v" => [1_i64, 2, 3, 4])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("input", &input)?;
    let frame = engine.execute_sql(
        "SELECT CASE WHEN GROUPING(r) = 1 THEN 'Total' ELSE COALESCE(r, '(none)') END AS label, \
         GROUPING(r) AS g, SUM(v) AS s FROM input GROUP BY ROLLUP (r) ORDER BY s",
    )?;
    assert_eq!(text(&frame, "label")?, some(&["n", "(none)", "Total"]));
    let flags: Vec<i64> = frame.column("g")?.cast(&DataType::Int64)?.i64()?.into_no_null_iter().collect();
    assert_eq!(flags, [0, 0, 1]);
    Ok(())
}

#[test]
fn grouping_with_several_keys_is_a_bit_mask() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let frame = engine.execute_sql(
        "SELECT GROUPING(r, c) AS g, SUM(v) AS s FROM input GROUP BY CUBE (r, c) ORDER BY g, s",
    )?;
    let flags: Vec<i64> = frame.column("g")?.cast(&DataType::Int64)?.i64()?.into_no_null_iter().collect();
    assert_eq!(flags, [0, 0, 0, 1, 1, 2, 2, 3]);
    Ok(())
}
