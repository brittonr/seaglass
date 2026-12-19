//! DuckDB's `SEMI JOIN` / `ANTI JOIN` checked against DuckDB itself.
use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn semi_and_anti_joins_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE a (id BIGINT, v VARCHAR); CREATE TABLE b (id BIGINT, w VARCHAR);
         INSERT INTO a VALUES (1, 'a1'), (2, 'a2'), (2, 'a2b'), (NULL, 'anull'), (4, 'a4');
         INSERT INTO b VALUES (2, 'b2'), (3, 'b3'), (NULL, 'bnull'), (4, 'b4'), (4, 'b4b');",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("a", &df!("id" => [Some(1_i64), Some(2), Some(2), None, Some(4)], "v" => ["a1", "a2", "a2b", "anull", "a4"])?)?;
    engine.register_table("b", &df!("id" => [Some(2_i64), Some(3), None, Some(4), Some(4)], "w" => ["b2", "b3", "bnull", "b4", "b4b"])?)?;
    for sql in [
        // Duplicate matches (4 matches b4 and b4b) keep the left row once; NULL keys never match.
        "SELECT a.v AS v FROM a SEMI JOIN b ON a.id = b.id",
        "SELECT a.v AS v FROM a ANTI JOIN b ON a.id = b.id",
        "SELECT a.v AS v FROM a SEMI JOIN b ON a.id < b.id",
        "SELECT a.v AS v FROM a ANTI JOIN b ON a.id = b.id AND b.w = 'b4'",
        "SELECT x.v AS v FROM a AS x SEMI JOIN b AS y ON x.id = y.id WHERE x.v <> 'a2'",
        "SELECT v FROM a SEMI JOIN b USING (id)",
    ] {
        let mut statement = duck.prepare(sql)?;
        let mut theirs: Vec<Option<String>> = statement.query_map([], |row| row.get("v"))?.collect::<Result<_, _>>()?;
        let mut ours: Vec<Option<String>> =
            engine.execute_sql(sql)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
        theirs.sort();
        ours.sort();
        assert_eq!(ours, theirs, "{sql}");
    }
    // Only the left relation's columns remain.
    let all = engine.execute_sql("SELECT * FROM a SEMI JOIN b ON a.id = b.id")?;
    assert_eq!(all.get_column_names(), ["id", "v"]);
    Ok(())
}

#[test]
fn row_value_in_subqueries_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE a AS SELECT * FROM (VALUES (1,NULL,10),(2,1,NULL),(3,1,20),(4,2,30),(5,NULL,40)) v(id, parent, n);
         CREATE TABLE b AS SELECT * FROM (VALUES (2,1),(4,2),(5,NULL),(9,9)) v(x, y)",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "a",
        &df!("id" => [1_i32, 2, 3, 4, 5], "parent" => [None, Some(1_i32), Some(1), Some(2), None], "n" => [Some(10_i32), None, Some(20), Some(30), Some(40)])?,
    )?;
    engine.register_table("b", &df!("x" => [2_i32, 4, 5, 9], "y" => [Some(1_i32), Some(2), None, Some(9)])?)?;
    for query in [
        // A NULL in either tuple never matches.
        "SELECT id FROM a WHERE (id, parent) IN (SELECT x, y FROM b)",
        // The subquery reads the same table; outer columns are not captured by it.
        "SELECT id FROM a WHERE (id, parent) IN (SELECT id, parent FROM a WHERE n IS NULL)",
        "SELECT id FROM a WHERE n > 5 AND (parent, id) IN (SELECT y, x FROM b WHERE x > 2)",
        "SELECT id FROM a WHERE (id + 1, parent) IN (SELECT x + 1, y FROM b)",
        "SELECT a.id FROM a JOIN b ON a.id = b.x WHERE (a.id, a.parent) IN (SELECT x, y FROM b)",
    ] {
        let mut statement = duck.prepare(&format!("SELECT CAST(v AS VARCHAR) FROM ({query}) AS q(v) ORDER BY 1"))?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
        let mut ours: Vec<Option<String>> = engine.execute_sql(query)?.columns()[0]
            .cast(&DataType::String)?
            .str()?
            .iter()
            .map(|value| value.map(String::from))
            .collect();
        ours.sort();
        assert_eq!(ours, theirs, "{query}");
    }
    Ok(())
}

#[test]
fn order_by_correlated_subqueries_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE a AS SELECT * FROM (VALUES (1,NULL,10),(2,1,NULL),(3,1,20),(4,2,30),(5,NULL,40)) v(id, parent, n)")?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "a",
        &df!("id" => [1_i32, 2, 3, 4, 5], "parent" => [None, Some(1_i32), Some(1), Some(2), None], "n" => [Some(10_i32), None, Some(20), Some(30), Some(40)])?,
    )?;
    for (query, columns) in [
        ("SELECT id FROM a ORDER BY (SELECT COUNT(*) FROM a b WHERE b.parent = a.id) DESC, id LIMIT 2", &["id"][..]),
        ("SELECT id, n FROM a ORDER BY (SELECT MAX(n) FROM a) - n, id", &["id", "n"]),
        ("SELECT id AS k FROM a WHERE n IS NOT NULL ORDER BY (SELECT COUNT(*) FROM a b WHERE b.parent = a.id), k DESC", &["k"]),
    ] {
        let result = engine.execute_sql(query)?;
        let names: Vec<String> = result.get_column_names().iter().map(|name| name.to_string()).collect();
        assert_eq!(names, columns, "{query}: the sort column must not be output");
        let mut statement = duck.prepare(&format!("SELECT CAST(#1 AS VARCHAR) FROM ({query})"))?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
        let ours: Vec<Option<String>> = result.columns()[0].cast(&DataType::String)?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{query}");
    }
    Ok(())
}

#[test]
fn wildcards_beside_correlated_subqueries_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE a AS SELECT * FROM (VALUES (1,NULL),(2,1),(3,1),(4,2),(5,NULL)) v(id, parent)")?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("a", &df!("id" => [1_i32, 2, 3, 4, 5], "parent" => [None, Some(1_i32), Some(1), Some(2), None])?)?;
    for query in [
        "SELECT *, (SELECT COUNT(*) FROM a b WHERE b.parent = a.id) AS k FROM a ORDER BY id",
        "SELECT a.*, (SELECT COUNT(*) FROM a b WHERE b.parent = a.id) AS k FROM a ORDER BY id",
        "SELECT * FROM a WHERE (SELECT COUNT(*) FROM a b WHERE b.parent = a.id) > 0 ORDER BY id",
        "SELECT * FROM a ORDER BY (SELECT COUNT(*) FROM a b WHERE b.parent = a.id) DESC, id",
    ] {
        let result = engine.execute_sql(query)?;
        let mut statement = duck.prepare(query)?;
        let width = statement.query([])?.as_ref().map_or(0, |rows| rows.column_count());
        let names: Vec<String> = statement.column_names();
        let ours: Vec<String> = result.get_column_names().iter().map(|name| name.to_string()).collect();
        assert_eq!(ours, names, "{query}: helper columns must not appear in *");
        let casts: Vec<String> = (1..=width).map(|index| format!("COALESCE(CAST(#{index} AS VARCHAR), 'null')")).collect();
        let mut rows = duck.prepare(&format!("SELECT {} FROM ({query})", casts.join(" || '|' || ")))?;
        let theirs: Vec<String> = rows.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
        let ours: Vec<String> = (0..result.height())
            .map(|row| result.columns().iter().map(|column| column.get(row).map(|value| value.to_string()).unwrap_or_default()).collect::<Vec<_>>().join("|"))
            .collect();
        assert_eq!(ours, theirs, "{query}");
    }
    Ok(())
}

#[test]
fn aggregate_lateral_subqueries_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch(
        "CREATE TABLE a AS SELECT * FROM (VALUES (1,'x'),(2,'y'),(3,'y2'),(4,'n')) v(id, s);
         CREATE TABLE o AS SELECT * FROM (VALUES (1, 5), (1, 7), (3, 2)) v(k, amount)",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("a", &df!("id" => [1_i32, 2, 3, 4], "s" => ["x", "y", "y2", "n"])?)?;
    engine.register_table("o", &df!("k" => [1_i32, 1, 3], "amount" => [5_i32, 7, 2])?)?;
    for query in [
        // One row per outer row: NULL totals and zero counts where nothing matches.
        "SELECT s, l.total, l.cnt FROM a CROSS JOIN LATERAL (SELECT SUM(amount) AS total, COUNT(*) AS cnt FROM o WHERE o.k = a.id) l ORDER BY s",
        "SELECT s FROM a, LATERAL (SELECT COUNT(*) AS c FROM o WHERE o.k = a.id) l WHERE l.c > 0 ORDER BY s",
        "SELECT s, m FROM a, LATERAL (SELECT MAX(amount) AS m FROM o WHERE o.k = a.id) l ORDER BY m DESC NULLS LAST, s",
    ] {
        let result = engine.execute_sql(query)?;
        let width = result.width();
        let casts: Vec<String> = (1..=width).map(|index| format!("COALESCE(CAST(#{index} AS VARCHAR), 'null')")).collect();
        let mut statement = duck.prepare(&format!("SELECT {} FROM ({query})", casts.join(" || '|' || ")))?;
        let theirs: Vec<String> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
        let ours: Vec<String> = (0..result.height())
            .map(|row| {
                result.columns().iter().map(|column| column.get(row).map(|value| value.to_string().replace('"', "")).unwrap_or_default()).collect::<Vec<_>>().join("|")
            })
            .collect();
        assert_eq!(ours, theirs, "{query}");
    }
    Ok(())
}
