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
        reason = "integration test binary name is cargo-controlled; the test target exercises runtime-only engine APIs and cannot be const; the statement-and-clause pair reads clearly at each call site; and fallible Result propagation replaces assertions in the comparison helper"
    )
)]
//! Clauses the planner cannot apply must fail instead of being skipped.
//!
//! sqlparser accepts `TOP`, `FETCH FIRST`, `QUALIFY`, `DISTINCT ON`, a window
//! `OVER` clause, `SELECT * EXCEPT (...)`, and a bare column beside a
//! whole-table aggregate. The planner used to skip each one and return rows
//! that ignored it: `TOP 2` and `FETCH FIRST 2 ROWS ONLY` returned every row,
//! `DISTINCT ON (grp)` behaved like `DISTINCT`, `SUM(v) OVER (PARTITION BY grp)`
//! ran as the whole-table `SUM(v)`, `SELECT * EXCEPT (v)` still returned `v`,
//! and `SELECT id, SUM(v)` dropped `id` from the result.

use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

const TABLE: &str = "t";

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only engine APIs and cannot be const"
    )
)]
fn engine() -> Result<seaglass_sql::engine::WasmEngine, Box<dyn std::error::Error>> {
    let ids = Series::new("id".into(), [1_i64, 2, 3, 4, 5]);
    let groups = Series::new("grp".into(), ["a", "a", "b", "b", "c"]);
    let values = Series::new("v".into(), [1_i64, 2, 3, 4, 5]);
    let frame = DataFrame::new(
        ids.len(),
        vec![
            ids.into_column(),
            groups.into_column(),
            values.into_column(),
        ],
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine
        .register_table(TABLE, &frame)
        .map_err(|error| format!("register {TABLE}: {error}"))?;
    Ok(engine)
}

/// The statement must fail, and the failure must name the clause it refused.
fn assert_refused(sql: &str, clause: &str) -> Result<(), Box<dyn std::error::Error>> {
    match engine()?.execute_sql(sql) {
        Ok(frame) => {
            Err(format!("`{sql}` returned {} rows instead of failing", frame.height()).into())
        }
        Err(error) => {
            let message = error.to_string();
            if message.contains(clause) {
                Ok(())
            } else {
                Err(format!("`{sql}` failed with `{message}`, which does not name {clause}").into())
            }
        }
    }
}

fn row_count(engine: &seaglass_sql::engine::WasmEngine, sql: &str) -> Result<usize, String> {
    engine
        .execute_sql(sql)
        .map(|frame| frame.height())
        .map_err(|error| format!("`{sql}` failed: {error}"))
}

#[test]
fn a_literal_zero_divisor_is_refused() -> Result<(), Box<dyn std::error::Error>> {
    // Polars returns 0 for integer division by a literal 0 and inf/NaN for floats, while
    // a column divisor yields null; SQL treats division by zero as an error.
    assert_refused("select v / 0 from t", "Division by zero")?;
    assert_refused("select v / 0.0 from t", "Division by zero")?;
    assert_refused("select v / (0) from t", "Division by zero")?;
    assert_refused("select v / CAST(0 AS BIGINT) from t", "Division by zero")?;
    assert_refused("select v % -0 from t", "Modulo by zero")?;
    assert_refused("select v % 0 from t", "Modulo by zero")?;

    let frame = engine()?.execute_sql("select v / 2 as half, v / id as ratio from t")?;
    assert_eq!(frame.height(), 5, "a nonzero literal and a column divisor still run");
    Ok(())
}

#[test]
fn percent_row_limits_keep_the_rounded_up_share() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let ids = |sql: &str| -> Result<Vec<i64>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.column("id")?.i64()?.into_no_null_iter().collect())
    };
    // Five rows: 30% is 1.5 rows, kept as 2; OFFSET skips before the share is taken.
    assert_eq!(ids("select top 30 percent id from t order by id desc")?, [5, 4]);
    assert_eq!(ids("select id from t order by id offset 1 rows fetch first 40 percent rows only")?, [2, 3]);
    assert_refused("select id from t fetch first 101 percent rows only", "from 0 through 100")
}

#[test]
fn with_ties_keeps_rows_tied_with_the_last_one() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let ids = |sql: &str| -> Result<Vec<i64>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.column("id")?.i64()?.into_no_null_iter().collect())
    };
    // grp is a, a, b, b, c.
    assert_eq!(ids("select id from t order by grp fetch first 1 rows with ties")?, [1, 2]);
    assert_eq!(ids("select top 3 with ties id, grp from t order by grp")?, [1, 2, 3, 4]);
    assert_eq!(ids("select id from t order by grp offset 1 rows fetch first 1 rows with ties")?, [2]);
    assert_eq!(ids("select id, grp as g from t order by g desc fetch first 2 rows with ties")?, [5, 3, 4]);
    assert_refused("select id from t fetch first 1 rows with ties", "WITH TIES without ORDER BY")?;
    assert_refused(
        "select grp, count(*) from t group by grp order by grp fetch first 1 rows with ties",
        "WITH TIES with GROUP BY",
    )
}

#[test]
fn qualify_filters_projected_rows() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    assert_eq!(engine.execute_sql("select id from t qualify id > 2")?.height(), 3);
    Ok(())
}

#[test]
fn distinct_on_with_aggregates_is_refused() -> Result<(), Box<dyn std::error::Error>> {
    assert_refused(
        "select distinct on (grp) grp, count(*) from t group by grp",
        "DISTINCT ON with GROUP BY",
    )
}

#[test]
fn select_into_is_refused() -> Result<(), Box<dyn std::error::Error>> {
    assert_refused("select id into u from t", "INTO")
}

#[test]
fn windowed_aggregate_order_by_is_refused_outside_running_aggregates(
) -> Result<(), Box<dyn std::error::Error>> {
    // SUM/COUNT/MIN/MAX/AVG run as running aggregates (tests/running_window_aggregates.rs);
    // other aggregates with a window ORDER BY are still refused.
    assert_refused(
        "select id, median(v) over (partition by grp order by id) as s from t",
        "ORDER BY",
    )
}

#[test]
fn ranking_window_frames_are_ignored() -> Result<(), Box<dyn std::error::Error>> {
    let result = engine()?.execute_sql(
        "select row_number() over (order by id rows between unbounded preceding and current row) as n from t order by id",
    )?;
    let numbers: Vec<i64> = result.column("n")?.i64()?.iter().flatten().collect();
    assert_eq!(numbers, [1, 2, 3, 4, 5]);
    Ok(())
}

#[test]
fn whole_table_aggregate_with_a_bare_column_is_refused() -> Result<(), Box<dyn std::error::Error>>
{
    assert_refused("select id, sum(v) as s from t", "GROUP BY")
}

#[test]
fn whole_table_aggregate_with_a_bare_expression_is_refused(
) -> Result<(), Box<dyn std::error::Error>> {
    assert_refused("select id + 1 as next, count(*) as c from t", "GROUP BY")
}

#[test]
fn cast_format_is_refused_instead_of_ignored() -> Result<(), Box<dyn std::error::Error>> {
    assert_refused(
        "select cast(grp as date format 'DD/MM/YYYY') as d from t",
        "FORMAT",
    )
}

#[test]
fn wildcard_options_with_extra_projection_are_refused() -> Result<(), Box<dyn std::error::Error>> {
    assert_refused("select * exclude (v), v from t", "SELECT * options")
}

#[test]
fn recursive_ctes_run_until_a_round_adds_nothing() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let counted = engine.execute_sql(
        "with recursive c(x) as (select 1 union all select x + 1 from c where x < 3) select x from c",
    )?;
    let values: Vec<i64> = counted.column("x")?.cast(&DataType::Int64)?.i64()?.into_no_null_iter().collect();
    assert_eq!(values, [1, 2, 3]);
    seaglass_sql::engine::statement_translator::validate_query(
        "with recursive c(x) as (select 1 union all select x + 1 from c where x < 3) select x from c",
    )?;

    // UNION (without ALL) drops rows already produced, so a cycle ends.
    let edges = df!("src" => ["a", "b", "c", "c"], "dst" => ["b", "c", "a", "d"])?;
    let mut graph = seaglass_sql::engine::create_engine();
    graph.register_table("edges", &edges)?;
    let reached = graph.execute_sql(
        "with recursive reach(node) as (select 'a' union select e.dst from reach join edges e on reach.node = e.src) \
         select node from reach order by node",
    )?;
    let nodes: Vec<Option<&str>> = reached.column("node")?.str()?.iter().collect();
    assert_eq!(nodes, [Some("a"), Some("b"), Some("c"), Some("d")]);

    assert_refused(
        "with recursive c(x) as (select 1 union all select x + 1 from c) select x from c",
        "did not finish within 1000 rounds",
    )?;
    // A CTE column list names the columns; a count mismatch is refused.
    let named = engine.execute_sql("with c(n) as (select id from t) select * from c")?;
    assert_eq!(named.get_column_names()[0].as_str(), "n");
    assert_refused("with c(a, b) as (select id from t) select * from c", "names 2 columns")
}

#[test]
fn order_by_ordinal_with_a_wildcard_resolves() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    assert_eq!(engine.execute_sql("select * from t order by 1 desc")?.height(), 5);
    assert_eq!(
        engine.execute_sql("select id, v from t order by 2")?.height(),
        5
    );
    assert_eq!(engine.execute_sql("select * from t order by id")?.height(), 5);
    Ok(())
}

#[test]
fn unknown_qualified_wildcards_are_refused() -> Result<(), Box<dyn std::error::Error>> {
    assert_refused("select nosuch.* from t", "SELECT nosuch.*")?;
    Ok(())
}

#[test]
fn named_windows_are_inlined_and_unknown_names_refused() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    let frame = engine.execute_sql(
        "select id, sum(v) over w as s from t window w as (partition by grp) order by id",
    )?;
    let sums: Vec<i64> = frame.column("s")?.i64()?.into_no_null_iter().collect();
    assert_eq!(sums, [3, 3, 7, 7, 5]);
    assert_refused("select id, sum(v) over x from t window w as ()", "window 'x' is not defined")?;
    Ok(())
}

#[test]
fn multiset_set_operations_keep_copy_counts_and_match_nulls() -> Result<(), Box<dyn std::error::Error>> {
    let a = df!("x" => [Some(1_i64), Some(1), Some(1), Some(2), None, None, Some(3)])?;
    let b = df!("x" => [Some(1_i64), Some(1), Some(2), Some(2), None, Some(4)])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("a", &a)?;
    engine.register_table("b", &b)?;
    let values = |sql: &str| -> Result<Vec<Option<i64>>, Box<dyn std::error::Error>> {
        Ok(engine.execute_sql(sql)?.column("x")?.i64()?.iter().collect())
    };
    // min(m, n) copies for INTERSECT ALL, max(m - n, 0) for EXCEPT ALL; NULL equals NULL.
    assert_eq!(
        values("SELECT x FROM a INTERSECT ALL SELECT x FROM b ORDER BY x")?,
        [Some(1), Some(1), Some(2), None]
    );
    assert_eq!(values("SELECT x FROM a EXCEPT ALL SELECT x FROM b ORDER BY x")?, [Some(1), Some(3), None]);
    assert_eq!(values("SELECT x FROM a INTERSECT SELECT x FROM b ORDER BY x")?, [Some(1), Some(2), None]);
    assert_eq!(values("SELECT x FROM a EXCEPT SELECT x FROM b ORDER BY x")?, [Some(3)]);
    for sql in ["select grp from t intersect all select grp from t", "select grp from t except all select grp from t"] {
        seaglass_sql::engine::statement_translator::validate_query(sql)?;
    }
    Ok(())
}

#[test]
fn scalar_select_without_from_runs() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    assert_eq!(engine.execute_sql("select 1")?.height(), 1);
    Ok(())
}

#[test]
fn neighbouring_supported_forms_still_run() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine()?;
    assert_eq!(row_count(&engine, "select distinct grp from t")?, 3);
    assert_eq!(
        row_count(&engine, "select id from t order by id limit 2 offset 1")?,
        2
    );
    assert_eq!(
        row_count(&engine, "select grp, sum(v) as s from t group by grp")?,
        3
    );
    assert_eq!(
        row_count(&engine, "select sum(v) as s, count(*) as c from t")?,
        1
    );
    assert_eq!(
        row_count(
            &engine,
            "select id from (select id from t where id > 2) order by id"
        )?,
        3
    );
    Ok(())
}

#[test]
fn a_non_select_query_body_is_refused_before_the_run() -> Result<(), Box<dyn std::error::Error>> {
    // `validate_query` accepted a parenthesized query body; the run then refused it (exit 4).
    for sql in ["(select id from t)", "((select id from t))"] {
        match seaglass_sql::engine::statement_translator::validate_query(sql) {
            Ok(()) => return Err(format!("`{sql}` passed query validation").into()),
            Err(error) => {
                let message = error.to_string();
                if !message.contains("only SELECT, VALUES, and UNION/INTERSECT/EXCEPT") {
                    return Err(format!("`{sql}` failed with `{message}`").into());
                }
            }
        }
        assert_refused(sql, "only SELECT, VALUES, and UNION/INTERSECT/EXCEPT")?;
    }
    seaglass_sql::engine::statement_translator::validate_query(
        "select id from t union all select id from t",
    )?;
    Ok(())
}

#[test]
fn like_escape_names_the_character_that_makes_a_wildcard_literal(
) -> Result<(), Box<dyn std::error::Error>> {
    // sqlparser carries `escape_char` on LIKE; the translator must apply it, or a literal
    // underscore becomes a one-character wildcard and `a_b` matches `axb`.
    let names = Series::new("g".into(), ["a_b", "axb"]);
    let frame = DataFrame::new(names.len(), vec![names.into_column()])?;
    let mut sql_engine = seaglass_sql::engine::create_engine();
    sql_engine.register_table(TABLE, &frame)?;

    let rows = |sql: &str| -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let frame = sql_engine.execute_sql(sql)?;
        Ok(frame
            .column("g")?
            .str()?
            .iter()
            .flatten()
            .map(str::to_string)
            .collect())
    };
    assert_eq!(
        rows("select g from t where g like 'a|_b' escape '|'")?,
        vec!["a_b".to_string()]
    );
    assert_eq!(
        rows("select g from t where g not like 'a|_b' escape '|'")?,
        vec!["axb".to_string()]
    );
    assert_eq!(
        rows("select g from t where g like 'a_b'")?.len(),
        2,
        "without ESCAPE the underscore stays a one-character wildcard"
    );
    Ok(())
}

#[test]
fn similar_to_escape_makes_the_next_wildcard_literal() -> Result<(), Box<dyn std::error::Error>> {
    // `SimilarTo` carries its own `escape_char`; dropping it changes which rows match.
    let names = Series::new("g".into(), ["a_b", "axb"]);
    let frame = DataFrame::new(names.len(), vec![names.into_column()])?;
    let mut sql_engine = seaglass_sql::engine::create_engine();
    sql_engine.register_table(TABLE, &frame)?;

    let rows = |sql: &str| -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let frame = sql_engine.execute_sql(sql)?;
        Ok(frame
            .column("g")?
            .str()?
            .iter()
            .flatten()
            .map(str::to_string)
            .collect())
    };
    assert_eq!(
        rows("select g from t where g similar to 'a|_b' escape '|'")?,
        vec!["a_b".to_string()]
    );
    assert_eq!(
        rows("select g from t where g not similar to 'a|_b' escape '|'")?,
        vec!["axb".to_string()]
    );
    assert_eq!(
        rows("select g from t where g similar to 'a_b'")?.len(),
        2,
        "without ESCAPE the underscore stays a one-character wildcard"
    );
    Ok(())
}
