use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

fn engine() -> Result<seaglass_sql::engine::WasmEngine, Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("customers", &df!("c_id" => [1_i64, 2, 3], "c_name" => ["a", "b", "c"])?)?;
    engine.register_table("orders", &df!("o_id" => [10_i64, 11, 12], "o_customer" => [1_i64, 1, 2], "o_total" => [5.0_f64, 7.0, 3.0])?)?;
    Ok(engine)
}

#[test]
fn bare_outer_columns_correlate_subqueries() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let names = |sql: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        let result = engine.execute_sql(sql)?;
        Ok(result.column("c_name")?.str()?.iter().map(|value| value.map(str::to_string)).collect())
    };
    // `c_id` names the outer table: no inner table has it.
    assert_eq!(
        names("SELECT c_name FROM customers WHERE EXISTS (SELECT * FROM orders WHERE o_customer = c_id) ORDER BY c_name")?,
        [Some("a".into()), Some("b".into())]
    );
    assert_eq!(
        names("SELECT c_name FROM customers WHERE NOT EXISTS (SELECT * FROM orders WHERE o_customer = c_id)")?,
        [Some("c".into())]
    );
    Ok(())
}

#[test]
fn where_scalar_subqueries_join_under_aggregation() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    // Orders above their customer's average, totalled: only order 11 (7 > 6).
    let result = engine.execute_sql(
        "SELECT SUM(o_total) AS total FROM orders o WHERE o_total > (SELECT AVG(o_total) FROM orders i WHERE i.o_customer = o.o_customer)",
    )?;
    assert_eq!(result.column("total")?.f64()?.get(0), Some(7.0));
    Ok(())
}

#[test]
fn uncorrelated_in_subquery_is_not_bounded_by_the_in_list_limit() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let ids: Vec<i64> = (0..5_000).collect();
    engine.register_table("big", &df!("id" => ids.clone())?)?;
    engine.register_table("evens", &df!("id" => ids.iter().map(|id| id * 2).collect::<Vec<_>>())?)?;
    // 5,000 subquery rows exceed the 1,024-item IN-list budget a literal list would hit.
    let result = engine.execute_sql("SELECT COUNT(*) AS n FROM big WHERE id IN (SELECT id FROM evens WHERE id >= 0)")?;
    assert_eq!(result.column("n")?.get(0)?.extract::<i64>(), Some(2_500));
    Ok(())
}

#[test]
fn exists_correlates_on_non_equality_comparisons() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    // Order 1 has two suppliers, order 2 one, order 3 a NULL supplier beside 7.
    engine.register_table(
        "items",
        &df!("ord" => [1_i64, 1, 2, 3, 3], "supp" => [Some(7_i64), Some(8), Some(7), Some(7), None])?,
    )?;
    let orders = |sql: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.column("ord")?.i64()?.iter().collect())
    };
    // Another supplier on the same order: a NULL supplier never compares unequal.
    assert_eq!(
        orders("SELECT DISTINCT a.ord AS ord FROM items a WHERE a.supp = 7 AND EXISTS (SELECT * FROM items b WHERE b.ord = a.ord AND b.supp <> a.supp) ORDER BY a.ord")?,
        [Some(1)]
    );
    assert_eq!(
        orders("SELECT a.ord AS ord FROM items a WHERE a.supp = 7 AND NOT EXISTS (SELECT * FROM items b WHERE b.ord = a.ord AND a.supp < b.supp) ORDER BY a.ord")?,
        [Some(2), Some(3)]
    );
    Ok(())
}

#[test]
fn grouped_order_by_may_name_an_aliased_group_key() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let result = engine.execute_sql(
        "SELECT o_customer AS who, SUM(o_total) AS total FROM orders GROUP BY o_customer ORDER BY o_customer DESC",
    )?;
    assert_eq!(result.column("who")?.i64()?.iter().collect::<Vec<_>>(), [Some(2), Some(1)]);
    Ok(())
}
