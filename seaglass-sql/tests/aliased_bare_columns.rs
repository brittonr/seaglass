//! Unqualified column names over aliased tables and derived tables.

use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

fn engine() -> Result<impl SqlEngine, Box<dyn std::error::Error>> {
    let input = df!("id" => [1_i64, 2, 3], "name" => ["a", "b", "c"])?;
    let other = df!("id" => [1_i64, 2], "z" => ["x", "y"])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("input", &input)?;
    engine.register_table("other", &other)?;
    Ok(engine)
}

fn names(frame: &DataFrame) -> Vec<String> {
    frame.get_column_names().iter().map(|name| name.to_string()).collect()
}

fn strings(frame: &DataFrame, column: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    Ok(frame
        .column(column)?
        .cast(&DataType::String)?
        .str()?
        .iter()
        .map(|value| value.unwrap_or("NULL").to_string())
        .collect())
}

#[test]
fn bare_names_resolve_through_a_table_alias_and_keep_their_spelling()
-> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let frame = engine
        .execute_sql("SELECT t.id, name FROM input t WHERE id > 1 ORDER BY name DESC")?;
    assert_eq!(names(&frame), ["id", "name"]);
    assert_eq!(strings(&frame, "name")?, ["c", "b"]);
    Ok(())
}

#[test]
fn bare_names_resolve_in_grouped_queries() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let frame = engine.execute_sql(
        "SELECT name, COUNT(*) AS c FROM input t WHERE id < 3 \
         GROUP BY name HAVING name <> 'z' ORDER BY name DESC",
    )?;
    assert_eq!(names(&frame), ["name", "c"]);
    assert_eq!(strings(&frame, "name")?, ["b", "a"]);
    Ok(())
}

#[test]
fn bare_names_resolve_across_aliased_joins_and_derived_tables()
-> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let joined =
        engine.execute_sql("SELECT name, z FROM input i JOIN other o ON i.id = o.id ORDER BY z")?;
    assert_eq!(names(&joined), ["name", "z"]);
    assert_eq!(strings(&joined, "name")?, ["a", "b"]);

    let derived = engine.execute_sql("SELECT x FROM (SELECT id AS x FROM input) s")?;
    assert_eq!(names(&derived), ["x"]);
    assert_eq!(strings(&derived, "x")?, ["1", "2", "3"]);
    Ok(())
}

#[test]
fn a_select_alias_still_wins_in_order_by() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    // `id` names the output alias, not `t.id`, so rows sort by name text.
    let frame = engine.execute_sql("SELECT name AS id FROM input t ORDER BY id DESC")?;
    assert_eq!(strings(&frame, "id")?, ["c", "b", "a"]);
    Ok(())
}

#[test]
fn a_name_shared_by_two_relations_stays_ambiguous() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let error = engine
        .execute_sql("SELECT id FROM input i JOIN other o ON i.id = o.id")
        .expect_err("`id` exists in both relations")
        .to_string();
    assert!(error.contains("Ambiguous column reference 'id'"), "{error}");
    assert!(error.contains("i.id"), "{error}");
    assert!(error.contains("o.id"), "{error}");
    Ok(())
}

#[test]
fn select_star_over_an_alias_publishes_bare_names_unless_they_collide()
-> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let single = engine.execute_sql("SELECT * FROM input t WHERE id = 2")?;
    assert_eq!(names(&single), ["id", "name"]);
    assert_eq!(strings(&single, "name")?, ["b"]);

    let joined = engine.execute_sql("SELECT * FROM input i JOIN other o ON i.id = o.id")?;
    assert_eq!(names(&joined), ["i.id", "name", "o.id", "z"]);

    let qualified = engine.execute_sql("SELECT o.* FROM input i JOIN other o ON i.id = o.id")?;
    assert_eq!(names(&qualified), ["id", "z"]);
    Ok(())
}

#[test]
fn a_table_name_qualifies_its_columns_like_an_alias() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let single = engine.execute_sql("SELECT input.name FROM input WHERE input.id = 3")?;
    assert_eq!(strings(&single, "name")?, ["c"]);

    let joined = engine.execute_sql(
        "SELECT name, z FROM input LEFT JOIN other ON other.id = input.id ORDER BY input.id",
    )?;
    assert_eq!(strings(&joined, "z")?, ["x", "y", "NULL"]);

    let mixed = engine.execute_sql("SELECT name FROM input JOIN other o ON input.id = o.id")?;
    assert_eq!(strings(&mixed, "name")?, ["a", "b"]);

    let comma = engine.execute_sql("SELECT * FROM input, other WHERE input.id = other.id")?;
    assert_eq!(names(&comma), ["input.id", "name", "other.id", "z"]);
    Ok(())
}

#[test]
fn using_joins_keep_unprefixed_names() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let frame = engine.execute_sql("SELECT * FROM input JOIN other USING (id)")?;
    assert_eq!(names(&frame), ["id", "name", "z"]);
    let qualified =
        engine.execute_sql("SELECT input.name, z FROM input JOIN other USING (id) ORDER BY z")?;
    assert_eq!(strings(&qualified, "z")?, ["x", "y"]);
    Ok(())
}

#[test]
fn using_joins_work_between_aliased_relations() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let inner = engine.execute_sql("SELECT * FROM input i JOIN other o USING (id)")?;
    assert_eq!(names(&inner), ["id", "name", "z"]);
    assert_eq!(strings(&inner, "z")?, ["x", "y"]);

    let full = engine
        .execute_sql("SELECT id, name, z FROM input i FULL JOIN other o USING (id) ORDER BY id")?;
    assert_eq!(strings(&full, "id")?, ["1", "2", "3"]);
    assert_eq!(strings(&full, "z")?, ["x", "y", "NULL"]);

    let derived = engine.execute_sql("SELECT * FROM (SELECT * FROM input) s JOIN other USING (id)")?;
    assert_eq!(names(&derived), ["id", "name", "z"]);
    Ok(())
}

#[test]
fn on_conditions_resolve_unqualified_names_through_aliases() -> Result<(), Box<dyn std::error::Error>> {
    let input = df!("id" => [1_i64, 2, 3], "name" => ["a", "b", "c"])?;
    let lookup = df!("oid" => [1_i64, 2, 4], "z" => ["x", "y", "w"])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("input", &input)?;
    engine.register_table("lookup", &lookup)?;
    for sql in [
        "SELECT name, z FROM input i JOIN lookup l ON id = oid ORDER BY z",
        "SELECT name, z FROM input i JOIN lookup l ON oid = i.id ORDER BY z",
        "SELECT input.name AS name, z FROM input JOIN lookup ON id = oid ORDER BY z",
    ] {
        let frame = engine.execute_sql(sql)?;
        assert_eq!(strings(&frame, "name")?, ["a", "b"], "{sql}");
        assert_eq!(strings(&frame, "z")?, ["x", "y"], "{sql}");
    }
    Ok(())
}

#[test]
fn natural_joins_use_every_shared_column() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let inner = engine.execute_sql("SELECT * FROM input NATURAL JOIN other")?;
    assert_eq!(names(&inner), ["id", "name", "z"]);
    assert_eq!(strings(&inner, "z")?, ["x", "y"]);

    let left = engine.execute_sql("SELECT * FROM input i NATURAL LEFT JOIN other o ORDER BY id")?;
    assert_eq!(strings(&left, "z")?, ["x", "y", "NULL"]);

    let lonely = df!("w" => [9_i64])?;
    let mut crossed = seaglass_sql::engine::create_engine();
    crossed.register_table("input", &df!("id" => [1_i64, 2])?)?;
    crossed.register_table("lonely", &lonely)?;
    let product = crossed.execute_sql("SELECT * FROM input NATURAL JOIN lonely")?;
    assert_eq!(names(&product), ["id", "w"]);
    assert_eq!(product.height(), 2, "no shared column makes a cross join");
    Ok(())
}

#[test]
fn inner_using_joins_accept_the_qualified_key() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let frame = engine.execute_sql(
        "SELECT i.id, o.id, name, z FROM input i JOIN other o USING (id) WHERE o.id > 1 ORDER BY i.id",
    )?;
    assert_eq!(names(&frame), ["i.id", "o.id", "name", "z"]);
    assert_eq!(strings(&frame, "i.id")?, ["2"]);
    let natural = engine.execute_sql("SELECT i.id FROM input i NATURAL JOIN input j ORDER BY i.id")?;
    assert_eq!(strings(&natural, "i.id")?, ["1", "2", "3"]);

    // The preserved side of an outer join keeps its key: `i.id` after a LEFT join.
    let left = engine.execute_sql("SELECT i.id, z FROM input i LEFT JOIN other o USING (id) ORDER BY i.id")?;
    assert_eq!(strings(&left, "i.id")?, ["1", "2", "3"]);
    assert_eq!(strings(&left, "z")?, ["x", "y", "NULL"]);
    // The other side reads NULL where it supplied no row, which the merged key
    // cannot express, so its qualified key stays unavailable.
    for sql in [
        "SELECT o.id FROM input i LEFT JOIN other o USING (id)",
        "SELECT i.id FROM input i FULL JOIN other o USING (id)",
    ] {
        let error = engine.execute_sql(sql).expect_err(sql);
        assert!(error.to_string().contains("unable to find column"), "{sql}: {error}");
    }
    Ok(())
}

#[test]
fn inner_joins_accept_conditions_beyond_key_equalities() -> Result<(), Box<dyn std::error::Error>> {
    let a = df!("id" => [1_i64, 2, 3], "v" => [5_i64, 15, 25])?;
    let b = df!("id" => [1_i64, 2, 3], "lo" => [0_i64, 10, 30], "hi" => [10_i64, 20, 40], "k" => ["x", "y", "z"])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("a", &a)?;
    engine.register_table("b", &b)?;
    let keyed = engine.execute_sql("SELECT a.id, k FROM a JOIN b ON a.id = b.id AND b.k <> 'y' ORDER BY a.id")?;
    assert_eq!(strings(&keyed, "k")?, ["x", "z"]);
    let ranged = engine.execute_sql("SELECT a.id, k FROM a JOIN b ON a.v BETWEEN b.lo AND b.hi ORDER BY a.id")?;
    assert_eq!(strings(&ranged, "k")?, ["x", "y"], "v = 25 falls in no range");
    let either = engine.execute_sql("SELECT a.id, k FROM a JOIN b ON a.id = b.id OR a.v > b.hi ORDER BY a.id, k")?;
    assert_eq!(strings(&either, "k")?, ["x", "x", "y", "x", "y", "z"]);

    // A LEFT join applies a condition on the joined table before matching, so
    // the left row stays with NULLs when its only match fails the condition.
    let left = engine.execute_sql("SELECT a.id, k FROM a LEFT JOIN b ON a.id = b.id AND b.k <> 'y' ORDER BY a.id")?;
    assert_eq!(strings(&left, "k")?, ["x", "NULL", "z"]);
    // A condition on the preserved table means "match only when it holds": a row
    // failing it appears once with NULLs.
    let preserved = engine.execute_sql("SELECT a.id, k FROM a LEFT JOIN b ON a.id = b.id AND a.v > 10 ORDER BY a.id")?;
    assert_eq!(strings(&preserved, "k")?, ["NULL", "y", "z"]);
    // In a FULL join both sides are preserved: a row failing its side's condition
    // appears once, unmatched. b's `y` row fails, so a.id 2 and b.id 2 come apart.
    let full = engine.execute_sql(
        "SELECT a.id AS aid, b.id AS bid FROM a FULL JOIN b ON a.id = b.id AND b.k <> 'y' ORDER BY aid, bid",
    )?;
    assert_eq!(strings(&full, "aid")?, ["1", "2", "3", "NULL"]);
    assert_eq!(strings(&full, "bid")?, ["1", "NULL", "3", "2"]);
    // A condition reading both tables: matched pairs, then each unmatched left row once.
    let mixed = engine.execute_sql(
        "SELECT a.id AS aid, k FROM a LEFT JOIN b ON a.id = b.id AND a.v > LENGTH(b.k) * 10",
    )?;
    assert_eq!(strings(&mixed, "aid")?, ["1", "2", "3"]);
    assert_eq!(strings(&mixed, "k")?, ["NULL", "y", "z"], "only 15 > 10 and 25 > 10 hold");
    Ok(())
}

#[test]
fn qualified_select_items_take_their_bare_name_unless_it_collides() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("a", &polars::prelude::df!("id" => [1_i32], "s" => ["x"])?)?;
    engine.register_table("b", &polars::prelude::df!("id" => [1_i32], "s" => ["y"])?)?;
    for (sql, expected) in [
        // As PostgreSQL and DuckDB: `t.col` outputs `col`, with or without an alias, grouped or not.
        ("SELECT a.id FROM a", &["id"][..]),
        ("SELECT x.id, x.s FROM a x", &["id", "s"]),
        ("SELECT a.id, COUNT(*) AS n FROM a GROUP BY a.id ORDER BY a.id", &["id", "n"]),
        ("SELECT a.id, b.s FROM a JOIN b ON a.id = b.id ORDER BY a.id", &["id", "s"]),
        // A frame cannot hold two columns of one name: colliding items stay qualified.
        ("SELECT a.id, b.id FROM a JOIN b ON a.id = b.id", &["a.id", "b.id"]),
        ("SELECT a.s, b.s AS s FROM a JOIN b ON a.id = b.id", &["a.s", "s"]),
    ] {
        let frame = engine.execute_sql(sql)?;
        assert_eq!(names(&frame), expected, "{sql}");
    }
    Ok(())
}
