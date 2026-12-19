use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn parenthesized_joins_act_as_relations() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t1", &df!("a" => [1_i64], "b" => [2_i64])?)?;
    engine.register_table("t2", &df!("a" => [3_i64], "b" => [4_i64])?)?;
    engine.register_table("t3", &df!("a" => [5_i64], "b" => [6_i64])?)?;
    let row = |sql: &str| -> Result<Vec<i64>, Box<dyn std::error::Error>> {
        let result = engine.execute_sql(sql)?;
        let mut values = Vec::new();
        for column in result.columns() {
            values.push(column.cast(&DataType::Int64)?.i64()?.get(0).ok_or("value")?);
        }
        Ok(values)
    };
    assert_eq!(row("SELECT * FROM (t1 CROSS JOIN t2) AS t CROSS JOIN t3")?, [1, 2, 3, 4, 5, 6]);
    assert_eq!(row("SELECT * FROM (t1 CROSS JOIN t2) AS t CROSS JOIN (t2 CROSS JOIN t3)")?, [1, 2, 3, 4, 3, 4, 5, 6]);
    Ok(())
}

#[test]
fn right_join_using_reads_each_column_from_its_own_relation(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "l",
        &df!(
            "k" => [Some(1_i64), Some(2), Some(4)],
            "k2" => [Some(1_i64), Some(2), Some(4)],
            "v" => [Some(10_i64), Some(20), Some(40)]
        )?,
    )?;
    engine.register_table(
        "r",
        &df!(
            "k" => [Some(2_i64), Some(3), Some(4)],
            "k2" => [Some(2_i64), Some(3), Some(4)],
            "w" => [Some(200_i64), Some(300), Some(400)]
        )?,
    )?;
    let frame = engine.execute_sql("SELECT * FROM l RIGHT JOIN r USING (k) ORDER BY k")?;
    let names: Vec<String> = frame.get_column_names().iter().map(|name| name.to_string()).collect();
    assert_eq!(names, ["k", "k2", "v", "k2_right", "w"]);
    // The unmatched right row (k = 3) keeps the left relation's k2 NULL and the right
    // relation's k2 = 3 under the suffixed name.
    let column = |index: usize| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(frame.columns()[index].cast(&DataType::Int64)?.i64()?.iter().collect())
    };
    assert_eq!(column(0)?, [Some(2), Some(3), Some(4)]);
    assert_eq!(column(1)?, [Some(2), None, Some(4)]);
    assert_eq!(column(2)?, [Some(20), None, Some(40)]);
    assert_eq!(column(3)?, [Some(2), Some(3), Some(4)]);
    assert_eq!(column(4)?, [Some(200), Some(300), Some(400)]);

    // An aliased relation keeps its internal qualified names for the non-key columns.
    let aliased = engine.execute_sql("SELECT * FROM l AS a RIGHT JOIN r AS b USING (k) ORDER BY k")?;
    let names: Vec<String> = aliased.get_column_names().iter().map(|name| name.to_string()).collect();
    assert_eq!(names, ["k", "a.k2", "v", "b.k2", "w"]);
    let column = |index: usize| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(aliased.columns()[index].cast(&DataType::Int64)?.i64()?.iter().collect())
    };
    assert_eq!(column(1)?, [Some(2), None, Some(4)]);
    assert_eq!(column(3)?, [Some(2), Some(3), Some(4)]);
    Ok(())
}

#[test]
fn a_later_join_may_use_the_merged_using_key(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("a", &df!("k" => [Some(1_i64), Some(2)], "x" => [Some(10_i64), Some(20)])?)?;
    engine.register_table("b", &df!("k" => [Some(2_i64), Some(3)], "y" => [Some(200_i64), Some(300)])?)?;
    engine.register_table("c", &df!("k" => [Some(2_i64), Some(4)], "z" => [Some(2000_i64), Some(4000)])?)?;
    for sql in [
        "SELECT * FROM a JOIN b USING (k) JOIN c ON k = c.k ORDER BY k",
        "SELECT * FROM a JOIN b USING (k) JOIN c ON c.k = k ORDER BY k",
        "SELECT k FROM a JOIN b USING (k) JOIN c ON k = c.k ORDER BY c.k",
    ] {
        let frame = engine.execute_sql(sql)?;
        assert_eq!(frame.height(), 1, "{sql}");
    }
    let frame = engine.execute_sql("SELECT * FROM a JOIN b USING (k) JOIN c ON k = c.k ORDER BY k")?;
    let names: Vec<String> = frame.get_column_names().iter().map(|name| name.to_string()).collect();
    assert_eq!(names, ["k", "x", "y", "c.k", "z"]);
    Ok(())
}
