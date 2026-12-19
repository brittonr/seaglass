//! Aggregate windows with ORDER BY are running aggregates.

use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

fn engine() -> Result<impl SqlEngine, Box<dyn std::error::Error>> {
    let frame = df!(
        "id" => [1_i64, 2, 3, 4, 5, 6],
        "g" => ["a", "b", "a", "b", "a", "a"],
        "k" => [Some(3_i64), Some(1), Some(1), Some(2), Some(3), None],
        "v" => [Some(10_i64), Some(1), None, Some(2), Some(5), Some(7)]
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    Ok(engine)
}

fn column(engine: &impl SqlEngine, window: &str) -> Result<Vec<Option<f64>>, Box<dyn std::error::Error>> {
    let frame = engine.execute_sql(&format!("SELECT id, {window} AS w FROM t ORDER BY id"))?;
    Ok(frame.column("w")?.cast(&DataType::Float64)?.f64()?.iter().collect())
}

#[test]
fn the_default_frame_includes_tied_rows_and_skips_nulls() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let over = "OVER (PARTITION BY g ORDER BY k)";
    // Partition a sorts as k = 1 (id 3), 3 (ids 1 and 5, tied), NULL (id 6, last).
    assert_eq!(column(&engine, &format!("SUM(v) {over}"))?, [Some(15.0), Some(1.0), None, Some(3.0), Some(15.0), Some(22.0)]);
    assert_eq!(column(&engine, &format!("COUNT(*) {over}"))?, [Some(3.0), Some(1.0), Some(1.0), Some(2.0), Some(3.0), Some(4.0)]);
    assert_eq!(column(&engine, &format!("COUNT(v) {over}"))?, [Some(2.0), Some(1.0), Some(0.0), Some(2.0), Some(2.0), Some(3.0)]);
    assert_eq!(column(&engine, &format!("MIN(v) {over}"))?, [Some(5.0), Some(1.0), None, Some(1.0), Some(5.0), Some(5.0)]);
    assert_eq!(column(&engine, &format!("MAX(v) {over}"))?, [Some(10.0), Some(1.0), None, Some(2.0), Some(10.0), Some(10.0)]);
    assert_eq!(column(&engine, &format!("AVG(v) {over}"))?, [Some(7.5), Some(1.0), None, Some(1.5), Some(7.5), Some(22.0 / 3.0)]);
    Ok(())
}

#[test]
fn rows_frames_stop_at_the_row_and_desc_puts_nulls_last() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let rows = "SUM(v) OVER (ORDER BY k ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW)";
    assert_eq!(column(&engine, rows)?, [Some(13.0), Some(1.0), Some(1.0), Some(3.0), Some(18.0), Some(25.0)]);
    let descending = "SUM(v) OVER (ORDER BY k DESC)";
    // NULL keys sort last in either direction (as in query ORDER BY and DuckDB).
    assert_eq!(column(&engine, descending)?, [Some(15.0), Some(18.0), Some(18.0), Some(17.0), Some(15.0), Some(25.0)]);
    Ok(())
}

#[test]
fn sliding_rows_frames_sum_count_and_average_the_last_rows() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!(
        "g" => ["a", "a", "a", "a", "b", "b"],
        "d" => [1_i64, 2, 3, 4, 1, 2],
        "v" => [Some(1.5_f64), Some(2.0), None, Some(4.0), Some(10.0), Some(20.0)]
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT SUM(v) OVER (PARTITION BY g ORDER BY d ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) AS s2, \
         AVG(v) OVER (PARTITION BY g ORDER BY d ROWS 2 PRECEDING) AS a3, \
         COUNT(v) OVER (PARTITION BY g ORDER BY d ROWS 1 PRECEDING) AS c2 FROM t ORDER BY g, d",
    )?;
    let floats = |name: &str| -> Result<Vec<Option<f64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.cast(&DataType::Float64)?.f64()?.iter().collect())
    };
    assert_eq!(floats("s2")?, [Some(1.5), Some(3.5), Some(2.0), Some(4.0), Some(10.0), Some(30.0)]);
    assert_eq!(floats("a3")?, [Some(1.5), Some(1.75), Some(1.75), Some(3.0), Some(10.0), Some(15.0)]);
    assert_eq!(floats("c2")?, [Some(1.0), Some(2.0), Some(1.0), Some(1.0), Some(1.0), Some(2.0)]);
    Ok(())
}

#[test]
fn other_frames_are_refused() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    for (sql, expected) in [
        ("SELECT SUM(v) OVER (ORDER BY k, v RANGE BETWEEN 1 PRECEDING AND CURRENT ROW) FROM t", "exactly one ORDER BY key"),
        ("SELECT MEDIAN(v) OVER (ORDER BY k RANGE BETWEEN CURRENT ROW AND UNBOUNDED FOLLOWING) FROM t", "window ORDER BY is supported"),
        ("SELECT MAX(v) OVER (ORDER BY k ROWS BETWEEN 1 FOLLOWING AND UNBOUNDED FOLLOWING) FROM t", "need both bounds"),
        ("SELECT NTH_VALUE(v, 1) OVER (ORDER BY k, v RANGE BETWEEN 1 PRECEDING AND CURRENT ROW) FROM t", "exactly one ORDER BY key"),
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains(expected), "{sql}: {error}");
    }
    Ok(())
}

#[test]
fn ranking_windows_order_by_several_keys() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!(
        "g" => ["a", "a", "a", "a", "b"],
        "d" => [Some(1_i64), Some(2), Some(2), None, Some(1)],
        "v" => [5_i64, 3, 9, 1, 4]
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT ROW_NUMBER() OVER (PARTITION BY g ORDER BY d DESC, v) AS rn, \
         RANK() OVER (PARTITION BY g ORDER BY d, v DESC) AS rk, \
         DENSE_RANK() OVER (ORDER BY g, d) AS dr, RANK() OVER (ORDER BY g, d) AS r2 FROM t",
    )?;
    let ints = |name: &str| -> Result<Vec<i64>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.i64()?.into_no_null_iter().collect())
    };
    // The NULL `d` sorts last under DESC too, as in DuckDB; `v` breaks the d = 2 tie.
    assert_eq!(ints("rn")?, [3, 1, 2, 4, 1]);
    assert_eq!(ints("rk")?, [1, 3, 2, 4, 1]);
    assert_eq!(ints("dr")?, [1, 2, 2, 3, 4]);
    assert_eq!(ints("r2")?, [1, 2, 2, 4, 5]);
    Ok(())
}

#[test]
fn whole_partition_frames_and_edge_values() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("g" => ["a", "a", "a", "b"], "d" => [2_i64, 1, 3, 1], "e" => [1_i64, 1, 1, 1], "v" => [20_i64, 10, 30, 40])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let full = "ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING";
    let result = engine.execute_sql(&format!(
        "SELECT LAST_VALUE(v) OVER (PARTITION BY g ORDER BY d {full}) AS lv, \
         FIRST_VALUE(v) OVER (PARTITION BY g ORDER BY e, d DESC) AS fv, \
         SUM(v) OVER (PARTITION BY g ORDER BY d {full}) AS s FROM t"
    ))?;
    let ints = |name: &str| -> Result<Vec<i64>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.i64()?.into_no_null_iter().collect())
    };
    assert_eq!(ints("lv")?, [30, 30, 30, 40]);
    assert_eq!(ints("fv")?, [30, 30, 30, 40], "`e` ties, so `d DESC` picks the first row");
    assert_eq!(ints("s")?, [60, 60, 60, 40]);

    Ok(())
}

#[test]
fn last_value_with_the_default_frame_reads_the_last_tied_row() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!(
        "g" => ["a", "a", "a", "a", "b"],
        "d" => [Some(1_i64), Some(2), Some(2), None, Some(1)],
        "v" => [Some(10_i64), Some(20), None, Some(40), Some(50)]
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT LAST_VALUE(v) OVER (PARTITION BY g ORDER BY d) AS peers, \
         LAST_VALUE(v) OVER (PARTITION BY g ORDER BY d ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) AS own \
         FROM t",
    )?;
    let values = |name: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.i64()?.iter().collect())
    };
    // The two d = 2 rows are peers; the frame ends at the later one, whose v is NULL.
    assert_eq!(values("peers")?, [Some(10), None, None, Some(40), Some(50)]);
    assert_eq!(values("own")?, [Some(10), Some(20), None, Some(40), Some(50)]);
    Ok(())
}

#[test]
fn nth_value_reads_the_nth_row_once_the_frame_reaches_it() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("g" => ["a", "a", "a", "a", "b"], "d" => [3_i64, 1, 2, 2, 1], "v" => [30_i64, 10, 20, 21, 50])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT NTH_VALUE(v, 2) OVER (PARTITION BY g ORDER BY d) AS n2, \
         NTH_VALUE(v, 3) OVER (PARTITION BY g ORDER BY d ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) AS w3 \
         FROM t",
    )?;
    let values = |name: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.i64()?.iter().collect())
    };
    // Partition a sorts as 10 (d = 1), 20 and 21 (d = 2, peers), 30 (d = 3).
    assert_eq!(values("n2")?, [Some(20), None, Some(20), Some(20), None]);
    assert_eq!(values("w3")?, [Some(21), Some(21), Some(21), Some(21), None]);
    Ok(())
}

#[test]
fn row_windows_take_several_keys_and_keep_mixed_orders_apart() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("g" => ["a", "a", "a", "a", "b"], "d" => [Some(2_i64), Some(1), Some(2), None, Some(1)], "v" => [20_i64, 10, 21, 40, 50])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    // Two windows over one partition whose keys differ only in direction; Polars
    // caches window sort orders by expression text, which must keep them apart.
    let result = engine.execute_sql(
        "SELECT LAG(v) OVER (PARTITION BY g ORDER BY d, v DESC) AS lg, \
         LEAD(v) OVER (PARTITION BY g ORDER BY d DESC, v) AS ld, \
         NTILE(2) OVER (PARTITION BY g ORDER BY d, v) AS nt FROM t",
    )?;
    let values = |name: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.cast(&DataType::Int64)?.i64()?.iter().collect())
    };
    // `d, v DESC` orders partition a as 10, 21, 20, 40; `d DESC, v` as 20, 21, 10, 40
    // (the NULL `d` last in both directions).
    assert_eq!(values("lg")?, [Some(21), None, Some(10), Some(20), None]);
    assert_eq!(values("ld")?, [Some(21), Some(40), Some(10), None, None]);
    // `d, v` orders partition a as 10, 20, 21, 40: two tiles of two.
    assert_eq!(values("nt")?, [Some(1), Some(1), Some(2), Some(2), Some(1)]);
    Ok(())
}

#[test]
fn rows_frames_may_reach_past_the_current_row() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("g" => ["a", "a", "a", "a", "b", "b"], "d" => [1_i64, 2, 3, 4, 1, 2], "v" => [Some(1_i64), Some(2), None, Some(4), Some(10), Some(20)])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT SUM(v) OVER (PARTITION BY g ORDER BY d ROWS BETWEEN 1 PRECEDING AND 1 FOLLOWING) AS centered, \
         AVG(v) OVER (PARTITION BY g ORDER BY d ROWS BETWEEN CURRENT ROW AND UNBOUNDED FOLLOWING) AS rest, \
         COUNT(*) OVER (PARTITION BY g ORDER BY d ROWS BETWEEN UNBOUNDED PRECEDING AND 1 FOLLOWING) AS upto \
         FROM t ORDER BY g, d",
    )?;
    let floats = |name: &str| -> Result<Vec<Option<f64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.cast(&DataType::Float64)?.f64()?.iter().collect())
    };
    assert_eq!(floats("centered")?, [Some(3.0), Some(3.0), Some(6.0), Some(4.0), Some(30.0), Some(30.0)]);
    assert_eq!(floats("rest")?, [Some(7.0 / 3.0), Some(3.0), Some(4.0), Some(4.0), Some(15.0), Some(20.0)]);
    assert_eq!(floats("upto")?, [Some(2.0), Some(3.0), Some(4.0), Some(4.0), Some(2.0), Some(2.0)]);
    Ok(())
}

#[test]
fn sliding_min_and_max_cover_finite_rows_frames() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("g" => ["a", "a", "a", "a", "a", "b"], "d" => [5_i64, 1, 2, 3, 4, 1], "v" => [Some(5_i64), Some(1), None, Some(9), Some(2), Some(7)])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT MAX(v) OVER (PARTITION BY g ORDER BY d ROWS BETWEEN 1 PRECEDING AND 1 FOLLOWING) AS mx, \
         MIN(v) OVER (PARTITION BY g ORDER BY d ROWS 2 PRECEDING) AS mn FROM t ORDER BY g, d",
    )?;
    let ints = |name: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.i64()?.iter().collect())
    };
    // Partition a in order: 1, NULL, 9, 2, 5.
    assert_eq!(ints("mx")?, [Some(1), Some(9), Some(9), Some(9), Some(5), Some(7)]);
    assert_eq!(ints("mn")?, [Some(1), Some(1), Some(1), Some(2), Some(2), Some(7)]);
    // A one-row frame is the row's own value.
    let own = engine.execute_sql("SELECT MIN(v) OVER (ORDER BY d ROWS BETWEEN CURRENT ROW AND CURRENT ROW) AS m, v FROM t")?;
    assert_eq!(own.column("m")?.i64()?.iter().collect::<Vec<_>>(), own.column("v")?.i64()?.iter().collect::<Vec<_>>());
    Ok(())
}

#[test]
fn min_and_max_over_frames_open_on_one_side() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("d" => [1_i64, 2, 3, 4, 5], "v" => [None, None, Some(9_i64), Some(2), Some(5)])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT MIN(v) OVER (ORDER BY d ROWS BETWEEN CURRENT ROW AND UNBOUNDED FOLLOWING) AS rest, \
         MAX(v) OVER (ORDER BY d ROWS BETWEEN 1 PRECEDING AND UNBOUNDED FOLLOWING) AS mx, \
         MIN(v) OVER (ORDER BY d ROWS BETWEEN UNBOUNDED PRECEDING AND 1 FOLLOWING) AS upto FROM t ORDER BY d",
    )?;
    let ints = |name: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.i64()?.iter().collect())
    };
    assert_eq!(ints("rest")?, [Some(2), Some(2), Some(2), Some(2), Some(5)]);
    assert_eq!(ints("mx")?, [Some(9), Some(9), Some(9), Some(9), Some(5)]);
    assert_eq!(ints("upto")?, [None, Some(9), Some(2), Some(2), Some(2)], "the first frame holds only NULLs");
    Ok(())
}

#[test]
fn frames_entirely_before_or_after_the_current_row() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("d" => [1_i64, 2, 3, 4, 5], "v" => [Some(1_i64), Some(2), None, Some(4), Some(5)])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT SUM(v) OVER (ORDER BY d ROWS BETWEEN 1 FOLLOWING AND 2 FOLLOWING) AS next2, \
         SUM(v) OVER (ORDER BY d ROWS BETWEEN 2 PRECEDING AND 1 PRECEDING) AS prev2, \
         COUNT(*) OVER (ORDER BY d ROWS BETWEEN 1 FOLLOWING AND UNBOUNDED FOLLOWING) AS later, \
         MAX(v) OVER (ORDER BY d ROWS BETWEEN 1 FOLLOWING AND 2 FOLLOWING) AS mx FROM t ORDER BY d",
    )?;
    let ints = |name: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.i64()?.iter().collect())
    };
    assert_eq!(ints("next2")?, [Some(2), Some(4), Some(9), Some(5), None]);
    assert_eq!(ints("prev2")?, [None, Some(1), Some(3), Some(2), Some(4)]);
    assert_eq!(ints("later")?, [Some(4), Some(3), Some(2), Some(1), Some(0)]);
    assert_eq!(ints("mx")?, [Some(2), Some(4), Some(5), Some(5), None]);
    Ok(())
}

#[test]
fn groups_frames_count_peer_groups() -> Result<(), Box<dyn std::error::Error>> {
    // Peer groups by d: {1, 2}, {4}, {8, NULL}.
    let frame = df!("d" => [1_i64, 1, 2, 3, 3], "v" => [Some(1_i64), Some(2), Some(4), Some(8), None])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT SUM(v) OVER (ORDER BY d GROUPS BETWEEN 1 PRECEDING AND CURRENT ROW) AS s, \
         COUNT(*) OVER (ORDER BY d GROUPS BETWEEN CURRENT ROW AND 1 FOLLOWING) AS c, \
         SUM(v) OVER (ORDER BY d GROUPS BETWEEN 1 FOLLOWING AND UNBOUNDED FOLLOWING) AS later FROM t ORDER BY d, v",
    )?;
    let ints = |name: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.i64()?.iter().collect())
    };
    assert_eq!(ints("s")?, [Some(3), Some(3), Some(7), Some(12), Some(12)]);
    assert_eq!(ints("c")?, [Some(3), Some(3), Some(3), Some(2), Some(2)]);
    assert_eq!(ints("later")?, [Some(12), Some(12), Some(8), None, None]);
    let error = engine
        .execute_sql("SELECT MAX(v) OVER (ORDER BY d GROUPS 1 PRECEDING) FROM t")
        .expect_err("GROUPS frames cover sums only");
    assert!(error.to_string().contains("GROUPS frames support SUM, COUNT, COUNT_STAR, COUNT_IF, AVG, STDDEV, and VARIANCE"), "{error}");
    Ok(())
}

#[test]
fn running_distinct_windows_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("d" => [1_i64, 2, 3, 3, 4], "v" => [Some("x"), Some("y"), Some("x"), None, Some("z")])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    for sql in [
        "SELECT COUNT(DISTINCT v) OVER (ORDER BY d) FROM t",
        "SELECT SUM(DISTINCT d) OVER (ORDER BY d) FROM t",
        "SELECT AVG(DISTINCT d) OVER (ORDER BY d) FROM t",
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains("DISTINCT window aggregates with an ORDER BY"), "{sql}: {error}");
    }
    Ok(())
}

#[test]
fn partition_sum_and_avg_distinct() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("g" => ["a", "a", "a", "a", "b"], "v" => [Some(5_i64), Some(3), Some(5), None, None])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT SUM(DISTINCT v) OVER (PARTITION BY g) AS s, AVG(DISTINCT v) OVER (PARTITION BY g) AS a FROM t",
    )?;
    let sums: Vec<Option<i64>> = result.column("s")?.i64()?.iter().collect();
    let averages: Vec<Option<f64>> = result.column("a")?.f64()?.iter().collect();
    assert_eq!(sums, [Some(8), Some(8), Some(8), Some(8), None], "b holds only NULLs");
    assert_eq!(averages, [Some(4.0), Some(4.0), Some(4.0), Some(4.0), None]);
    // DISTINCT does not change MIN or MAX.
    let extremes = engine.execute_sql(
        "SELECT MAX(DISTINCT v) OVER (PARTITION BY g) AS mx, MIN(DISTINCT v) OVER (ORDER BY v) AS mn FROM t ORDER BY g, v",
    )?;
    assert_eq!(extremes.column("mx")?.i64()?.iter().collect::<Vec<_>>(), [Some(5), Some(5), Some(5), Some(5), None]);
    Ok(())
}

#[test]
fn first_and_last_value_over_sliding_rows_frames() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("d" => [1_i64, 2, 3, 4, 5], "v" => [Some(10_i64), Some(20), None, Some(40), Some(50)])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT FIRST_VALUE(v) OVER (ORDER BY d ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) AS f, \
         LAST_VALUE(v) OVER (ORDER BY d ROWS BETWEEN CURRENT ROW AND 1 FOLLOWING) AS l FROM t ORDER BY d",
    )?;
    let ints = |name: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.i64()?.iter().collect())
    };
    // The frame edge row's own value, NULL included; clamped at the partition ends.
    assert_eq!(ints("f")?, [Some(10), Some(10), Some(20), None, Some(40)]);
    assert_eq!(ints("l")?, [Some(20), None, Some(40), Some(50), Some(50)]);
    Ok(())
}

#[test]
fn nth_value_over_sliding_rows_frames() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("d" => [1_i64, 2, 3, 4, 5], "v" => [Some(10_i64), Some(20), None, Some(40), Some(50)])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT NTH_VALUE(v, 2) OVER (ORDER BY d ROWS BETWEEN 1 PRECEDING AND 1 FOLLOWING) AS n2, \
         NTH_VALUE(v, 3) OVER (ORDER BY d ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) AS n3 FROM t ORDER BY d",
    )?;
    // Frames: [10,20], [10,20,N], [20,N,40], [N,40,50], [40,50].
    assert_eq!(result.column("n2")?.i64()?.iter().collect::<Vec<_>>(), [Some(20), Some(20), None, Some(40), Some(50)]);
    // A two-row frame never has a third row.
    assert_eq!(result.column("n3")?.i64()?.null_count(), 5);
    let open = engine.execute_sql(
        "SELECT NTH_VALUE(v, 2) OVER (ORDER BY d ROWS BETWEEN 1 PRECEDING AND UNBOUNDED FOLLOWING) AS a, \
         NTH_VALUE(v, 2) OVER (ORDER BY d ROWS BETWEEN UNBOUNDED PRECEDING AND 1 FOLLOWING) AS b FROM t ORDER BY d",
    )?;
    assert_eq!(open.column("a")?.i64()?.iter().collect::<Vec<_>>(), [Some(20), Some(20), None, Some(40), Some(50)]);
    assert_eq!(open.column("b")?.i64()?.iter().collect::<Vec<_>>(), [Some(20); 5]);
    Ok(())
}

#[test]
fn value_functions_over_frames_beside_the_row() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("d" => [1_i64, 2, 3, 4, 5], "v" => [Some(10_i64), Some(20), None, Some(40), Some(50)])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT FIRST_VALUE(v) OVER (ORDER BY d ROWS BETWEEN 1 FOLLOWING AND 2 FOLLOWING) AS f, \
         LAST_VALUE(v) OVER (ORDER BY d ROWS BETWEEN 2 PRECEDING AND 1 PRECEDING) AS l, \
         NTH_VALUE(v, 2) OVER (ORDER BY d ROWS BETWEEN 1 FOLLOWING AND UNBOUNDED FOLLOWING) AS n FROM t ORDER BY d",
    )?;
    let ints = |name: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.i64()?.iter().collect())
    };
    // Frames past the partition edge are empty and read NULL.
    assert_eq!(ints("f")?, [Some(20), None, Some(40), Some(50), None]);
    assert_eq!(ints("l")?, [None, Some(10), Some(20), None, Some(40)]);
    assert_eq!(ints("n")?, [None, Some(40), Some(50), None, None]);
    Ok(())
}

#[test]
fn value_functions_ignore_nulls_inside_sliding_frames() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("d" => [1_i64, 2, 3, 4, 5], "v" => [Some(10_i64), None, None, Some(40), Some(50)])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT FIRST_VALUE(v) IGNORE NULLS OVER (ORDER BY d ROWS BETWEEN 1 PRECEDING AND 1 FOLLOWING) AS f, \
         LAST_VALUE(v) IGNORE NULLS OVER (ORDER BY d ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) AS l, \
         NTH_VALUE(v, 2) IGNORE NULLS OVER (ORDER BY d ROWS BETWEEN CURRENT ROW AND UNBOUNDED FOLLOWING) AS n FROM t ORDER BY d",
    )?;
    let ints = |name: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.i64()?.iter().collect())
    };
    // Frames: [10,N], [10,N,N], [N,N,40], [N,40,50], [40,50].
    assert_eq!(ints("f")?, [Some(10), Some(10), Some(40), Some(40), Some(40)]);
    // Frames: [10], [10,N], [N,N], [N,40], [40,50]: the frame start bounds the search.
    assert_eq!(ints("l")?, [Some(10), Some(10), None, Some(40), Some(50)]);
    assert_eq!(ints("n")?, [Some(40), Some(50), Some(50), Some(50), None]);
    Ok(())
}

#[test]
fn running_stddev_and_variance() -> Result<(), Box<dyn std::error::Error>> {
    // Large magnitudes: the spread is 2, 4, 9 around 10^9.
    let frame = df!("d" => [1_i64, 2, 3, 4], "v" => [Some(1_000_000_002_i64), Some(1_000_000_004), None, Some(1_000_000_009)])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT STDDEV(v) OVER (ORDER BY d) AS sd, VAR_POP(v) OVER (ORDER BY d) AS vp, \
         VARIANCE(v) OVER (ORDER BY d ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) AS vs FROM t ORDER BY d",
    )?;
    let floats = |name: &str| -> Result<Vec<Option<f64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.f64()?.iter().collect())
    };
    let close = |actual: Vec<Option<f64>>, expected: [Option<f64>; 4]| {
        for (got, want) in actual.into_iter().zip(expected) {
            match (got, want) {
                (Some(got), Some(want)) => assert!((got - want).abs() < 1e-9, "{got} vs {want}"),
                (got, want) => assert_eq!(got, want),
            }
        }
    };
    // A single value has no sample spread.
    close(floats("sd")?, [None, Some(2_f64.sqrt()), Some(2_f64.sqrt()), Some(13_f64.sqrt())]);
    close(floats("vp")?, [Some(0.0), Some(1.0), Some(1.0), Some(26.0 / 3.0)]);
    close(floats("vs")?, [None, Some(2.0), None, None]);
    Ok(())
}

#[test]
fn boolean_windows_test_all_and_any() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("g" => ["a", "a", "a", "b"], "d" => [1_i64, 2, 3, 1], "b" => [Some(true), None, Some(false), None], "v" => [1_i64, 2, 3, 4])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT BOOL_AND(b) OVER (PARTITION BY g) AS every_b, BOOL_OR(b) OVER (PARTITION BY g) AS any_b, \
         BOOL_OR(v > 2) OVER (PARTITION BY g ORDER BY d) AS seen, EVERY(v < 3) OVER (PARTITION BY g ORDER BY d) AS so_far, \
         STDDEV_SAMP(v) OVER (PARTITION BY g ORDER BY d) AS sd FROM t ORDER BY g, d",
    )?;
    let bools = |name: &str| -> Result<Vec<Option<bool>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.bool()?.iter().collect())
    };
    // Partition b holds only a NULL, so its all/any test is NULL.
    assert_eq!(bools("every_b")?, [Some(false), Some(false), Some(false), None]);
    assert_eq!(bools("any_b")?, [Some(true), Some(true), Some(true), None]);
    assert_eq!(bools("seen")?, [Some(false), Some(false), Some(true), Some(true)]);
    assert_eq!(bools("so_far")?, [Some(true), Some(true), Some(false), Some(false)]);
    assert_eq!(result.column("sd")?.f64()?.get(1), Some(2_f64.sqrt() / 2.0));
    Ok(())
}

#[test]
fn lag_and_lead_accept_per_row_offsets() -> Result<(), Box<dyn std::error::Error>> {
    let frame = df!("d" => [4_i64, 1, 3, 2], "k" => [Some(1_i64), Some(0), None, Some(2)], "v" => [40_i64, 10, 30, 20])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT LAG(v, k) OVER (ORDER BY d) AS lg, LEAD(v, k, -1) OVER (ORDER BY d) AS ld FROM t ORDER BY d",
    )?;
    // Offsets by d: 0, 2, NULL, 1. A NULL offset reads NULL; past the edge, the default.
    assert_eq!(result.column("lg")?.i64()?.iter().collect::<Vec<_>>(), [Some(10), None, None, Some(30)]);
    assert_eq!(result.column("ld")?.i64()?.iter().collect::<Vec<_>>(), [Some(10), Some(40), None, Some(-1)]);
    Ok(())
}

#[test]
fn wide_sliding_min_and_max_match_brute_force() -> Result<(), Box<dyn std::error::Error>> {
    // Frames wider than 100 rows use a doubling table; check it row by row.
    let n = 600_usize;
    let groups: Vec<&str> = (0..n).map(|i| if i % 3 == 0 { "a" } else { "b" }).collect();
    let values: Vec<Option<i64>> = (0..n)
        .map(|i| if i % 17 == 0 { None } else { i64::try_from((i * 7919) % 1009).ok() })
        .collect();
    let order: Vec<i64> = (0..n).filter_map(|i| i64::try_from(i).ok()).collect();
    let frame = df!("g" => groups.clone(), "d" => order, "v" => values.clone())?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    for (bounds, start, end, minimum) in [
        ("150 PRECEDING AND 30 FOLLOWING", -150_i64, 30_i64, true),
        ("5 FOLLOWING AND 300 FOLLOWING", 5, 300, false),
        ("200 PRECEDING AND 101 PRECEDING", -200, -101, false),
    ] {
        let name = if minimum { "MIN" } else { "MAX" };
        let result = engine.execute_sql(&format!(
            "SELECT {name}(v) OVER (PARTITION BY g ORDER BY d ROWS BETWEEN {bounds}) AS m FROM t ORDER BY d"
        ))?;
        let got: Vec<Option<i64>> = result.column("m")?.i64()?.iter().collect();
        for (row, got) in got.into_iter().enumerate() {
            let peers: Vec<usize> = (0..n).filter(|&other| groups[other] == groups[row]).collect();
            let at = peers.iter().position(|&other| other == row).and_then(|at| i64::try_from(at).ok()).unwrap_or(0);
            let last = i64::try_from(peers.len()).unwrap_or(0) - 1;
            let in_frame = (at + start).max(0)..=(at + end).min(last);
            let seen = in_frame.filter_map(|index| usize::try_from(index).ok().and_then(|index| values[peers[index]]));
            let want = if minimum { seen.min() } else { seen.max() };
            assert_eq!(got, want, "{bounds}, row {row}");
        }
    }
    Ok(())
}

#[test]
fn range_frames_with_offsets_match_brute_force() -> Result<(), Box<dyn std::error::Error>> {
    // Keys with ties, fractions, and NULLs in two partitions; frames by key value.
    let n = 120_usize;
    let groups: Vec<&str> = (0..n).map(|i| if i % 3 == 0 { "a" } else { "b" }).collect();
    let keys: Vec<Option<f64>> = (0..n)
        .map(|i| (i % 29 != 0).then(|| f64::from(u32::try_from((i * 37) % 50).unwrap_or(0)) / 2.0))
        .collect();
    let values: Vec<Option<i64>> = (0..n).map(|i| (i % 13 != 0).then(|| i64::try_from((i * 7919) % 101).unwrap_or(0))).collect();
    let ids: Vec<i64> = (0..n).filter_map(|i| i64::try_from(i).ok()).collect();
    let frame = df!("g" => groups.clone(), "k" => keys.clone(), "v" => values.clone(), "id" => ids)?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    for (bounds, low, high, descending) in [
        ("2.5 PRECEDING AND 1 FOLLOWING", Some(-2.5), Some(1.0), false),
        ("1 FOLLOWING AND 4 FOLLOWING", Some(1.0), Some(4.0), false),
        ("UNBOUNDED PRECEDING AND 2 FOLLOWING", None, Some(2.0), false),
        ("3 PRECEDING AND CURRENT ROW", Some(-3.0), Some(0.0), true),
    ] {
        let direction = if descending { "DESC" } else { "" };
        let result = engine.execute_sql(&format!(
            "SELECT SUM(v) OVER (PARTITION BY g ORDER BY k {direction} RANGE BETWEEN {bounds}) AS s FROM t ORDER BY id"
        ))?;
        let sums: Vec<Option<i64>> = result.column("s")?.cast(&DataType::Int64)?.i64()?.iter().collect();
        for (row, got) in sums.into_iter().enumerate() {
            let in_frame = |other: usize| {
                groups[other] == groups[row]
                    && match (keys[row], keys[other]) {
                        (None, other_key) => other_key.is_none(),
                        // NULLs sort last ascending and first descending; only an unbounded side reaches them.
                        (Some(_), None) => if descending { low.is_none() } else { high.is_none() },
                        (Some(key), Some(other_key)) => {
                            let (from, to) = if descending {
                                (high.map(|offset| key - offset), low.map(|offset| key - offset))
                            } else {
                                (low.map(|offset| key + offset), high.map(|offset| key + offset))
                            };
                            from.is_none_or(|from| other_key >= from) && to.is_none_or(|to| other_key <= to)
                        }
                    }
            };
            let seen: Vec<i64> = (0..n).filter(|&other| in_frame(other)).filter_map(|other| values[other]).collect();
            let want = (!seen.is_empty()).then(|| seen.iter().sum::<i64>());
            assert_eq!(got, want, "{bounds} {direction}, row {row}");
        }
    }
    Ok(())
}

#[test]
fn range_frames_accept_interval_offsets_on_date_keys() -> Result<(), Box<dyn std::error::Error>> {
    // A trailing 7-day sum over dates with gaps and a tie.
    let days = [1_u32, 2, 2, 5, 9, 10, 17, 30];
    let text: Vec<String> = days.iter().map(|day| format!("2024-01-{day:02}")).collect();
    let values: Vec<i64> = (1..=8).collect();
    let frame = df!("s" => text, "v" => values.clone())?
        .lazy()
        .with_column(col("s").str().to_date(StrptimeOptions::default()).alias("d"))
        .collect()?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT SUM(v) OVER (ORDER BY d RANGE BETWEEN INTERVAL '7 days' PRECEDING AND CURRENT ROW) AS week FROM t ORDER BY s, v",
    )?;
    let weekly: Vec<i64> = result.column("week")?.cast(&DataType::Int64)?.i64()?.into_no_null_iter().collect();
    let expected: Vec<i64> = days
        .iter()
        .map(|day| days.iter().zip(&values).filter(|(other, _)| **other + 7 >= *day && **other <= *day).map(|(_, value)| value).sum())
        .collect();
    assert_eq!(weekly, expected);
    let error = engine
        .execute_sql("SELECT SUM(v) OVER (ORDER BY d RANGE BETWEEN INTERVAL '1 month' PRECEDING AND CURRENT ROW) FROM t")
        .expect_err("months vary");
    assert!(error.to_string().contains("months and years vary in length"), "{error}");
    Ok(())
}

#[test]
fn range_frames_take_min_and_max_by_key_value() -> Result<(), Box<dyn std::error::Error>> {
    let n = 90_usize;
    let groups: Vec<&str> = (0..n).map(|i| if i % 3 == 0 { "a" } else { "b" }).collect();
    let keys: Vec<Option<f64>> = (0..n)
        .map(|i| (i % 23 != 0).then(|| f64::from(u32::try_from((i * 37) % 40).unwrap_or(0)) / 2.0))
        .collect();
    let values: Vec<Option<i64>> = (0..n).map(|i| (i % 11 != 0).then(|| i64::try_from((i * 7919) % 101).unwrap_or(0))).collect();
    let ids: Vec<i64> = (0..n).filter_map(|i| i64::try_from(i).ok()).collect();
    let frame = df!("g" => groups.clone(), "k" => keys.clone(), "v" => values.clone(), "id" => ids)?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    for (function, low, high) in [("MIN", -2.5_f64, 1.0_f64), ("MAX", 1.0, 4.0)] {
        let result = engine.execute_sql(&format!(
            "SELECT {function}(v) OVER (PARTITION BY g ORDER BY k RANGE BETWEEN {} {} AND {} FOLLOWING) AS m FROM t ORDER BY id",
            low.abs(),
            if low < 0.0 { "PRECEDING" } else { "FOLLOWING" },
            high
        ))?;
        let got: Vec<Option<i64>> = result.column("m")?.cast(&DataType::Int64)?.i64()?.iter().collect();
        for (row, got) in got.into_iter().enumerate() {
            let seen = (0..n).filter(|&other| {
                groups[other] == groups[row]
                    && match (keys[row], keys[other]) {
                        (None, other_key) => other_key.is_none(),
                        (Some(_), None) => false,
                        (Some(key), Some(other_key)) => other_key >= key + low && other_key <= key + high,
                    }
            });
            let seen = seen.filter_map(|other| values[other]);
            let want = if function == "MIN" { seen.min() } else { seen.max() };
            assert_eq!(got, want, "{function}, row {row}");
        }
    }
    Ok(())
}

#[test]
fn range_frames_pick_first_last_and_nth_values() -> Result<(), Box<dyn std::error::Error>> {
    // Distinct keys: rows tied on the key have no defined order within a frame.
    let frame = df!("k" => [1.0_f64, 2.0, 3.0, 5.0, 8.0], "v" => [Some(10_i64), None, Some(30), Some(40), Some(80)])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql(
        "SELECT FIRST_VALUE(v) OVER (ORDER BY k RANGE BETWEEN 1 PRECEDING AND CURRENT ROW) AS f, \
         LAST_VALUE(v) OVER (ORDER BY k RANGE BETWEEN CURRENT ROW AND 2 FOLLOWING) AS l, \
         NTH_VALUE(v, 2) IGNORE NULLS OVER (ORDER BY k RANGE BETWEEN 1 PRECEDING AND 2 FOLLOWING) AS n FROM t ORDER BY k",
    )?;
    let ints = |name: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(result.column(name)?.cast(&DataType::Int64)?.i64()?.iter().collect())
    };
    // FIRST over [k-1, k]: k=3 starts at k=2, whose value is NULL.
    assert_eq!(ints("f")?, [Some(10), Some(10), None, Some(40), Some(80)]);
    assert_eq!(ints("l")?, [Some(30), Some(30), Some(40), Some(40), Some(80)]);
    // The second non-NULL value in [k-1, k+2].
    assert_eq!(ints("n")?, [Some(30), Some(30), Some(40), None, None]);
    Ok(())
}
