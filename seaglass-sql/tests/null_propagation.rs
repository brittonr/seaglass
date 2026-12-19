#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! String NULL propagation across concatenation and substring bounds.

use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

const TABLE: &str = "t";

#[test]
fn concat_propagates_null_like_the_operator() -> Result<(), Box<dyn std::error::Error>> {
    // `||` propagates NULL, while `CONCAT` follows DuckDB and skips NULL operands.
    let ids = Series::new("id".into(), [1_i64, 2]);
    let text = Series::new("g".into(), [Some("abc"), None]);
    let frame = DataFrame::new(ids.len(), vec![ids.into_column(), text.into_column()])?;
    let mut sql_engine = seaglass_sql::engine::create_engine();
    sql_engine.register_table(TABLE, &frame)?;

    let values = |query: &str| -> Result<Vec<Option<String>>, Box<dyn std::error::Error>> {
        let frame = sql_engine.execute_sql(query)?;
        Ok(frame
            .column("s")?
            .str()?
            .iter()
            .map(|value| value.map(str::to_string))
            .collect())
    };
    assert_eq!(values("select g || 'x' as s from t")?, vec![Some("abcx".to_string()), None]);
    assert_eq!(values("select concat(g, 'x') as s from t")?, vec![Some("abcx".to_string()), Some("x".to_string())]);
    assert_eq!(
        values("select coalesce(g, 'y') as s from t")?,
        vec![Some("abc".to_string()), Some("y".to_string())]
    );
    Ok(())
}

#[test]
fn substring_null_lengths_propagate_without_becoming_unbounded() -> Result<(), Box<dyn std::error::Error>> {
    let text = Series::new("s".into(), [Some("abcdef"), Some("åé😀z"), None]);
    let length = Series::full_null("length".into(), text.len(), &DataType::Null);
    let frame = DataFrame::new(text.len(), vec![text.into_column(), length.into_column()])?;
    let empty = frame.head(Some(0));
    let mut engine = seaglass_sql::engine::create_engine();
    for (table, input) in [("full_input", &frame), ("empty_input", &empty)] {
        engine.register_table(table, input)?;
        for expression in ["SUBSTRING(s FROM 1 FOR NULL)", "SUBSTR(s, 1, length)"] {
            let result = engine.execute_sql(&format!("SELECT {expression} AS value FROM {table}"))?;
            let values: Vec<_> = result.column("value")?.str()?.iter().collect();
            assert_eq!(values, vec![None::<&str>; input.height()], "{table}: {expression}");
        }
    }
    for (expression, expected) in [
        ("SUBSTR(s, 1)", vec![Some("abcdef"), Some("åé😀z"), None]),
        ("SUBSTR(s, 1, 2)", vec![Some("ab"), Some("åé"), None]),
    ] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS value FROM full_input"))?;
        assert_eq!(result.column("value")?.str()?.iter().collect::<Vec<_>>(), expected, "{expression}");
    }
    assert!(engine.execute_sql("SELECT SUBSTR(s, 1, TRUE) FROM full_input").is_err());
    Ok(())
}
