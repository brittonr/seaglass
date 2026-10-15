#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Integration tests for SqlQuery timestamp propagation through pipeline execution.

#![allow(unknown_lints)]

use chrono::{NaiveDate, TimeZone, Utc};
use polars::prelude::*;
use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
use seaglass_pipeline::executor::reapply_node_transformations_at;
use seaglass_pipeline::executor::transformation_executor::apply_node_transformations_lazy;
use seaglass_pipeline::lazy_execution::ExecutionContext;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::pipeline::Pipeline;
use seaglass_types::pipeline::transformation::Transformation;
use std::collections::HashMap;

const EMPLOYEE_COUNT: usize = 5;

fn must_ok<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{context}: {error:?}"),
    }
}

fn employees() -> DataFrame {
    must_ok(
        DataFrame::new(
            EMPLOYEE_COUNT,
            vec![
                Column::new("name".into(), &["Alice", "Bob", "Carol", "Dave", "Eve"]),
                Column::new("dept".into(), &["Eng", "Eng", "Sales", "Sales", "Eng"]),
                Column::new(
                    "salary".into(),
                    &[80_000_i64, 95_000, 60_000, 70_000, 110_000],
                ),
            ],
        ),
        "employees dataframe should build",
    )
}

fn sql_query_transformation(query: &str) -> Transformation {
    let mut transformation = Transformation::new("SqlQuery", "*", "SQL timestamp regression");
    transformation.enabled = true;
    transformation.index = 0;
    let mut params = HashMap::new();
    params.insert("query".to_string(), query.to_string());
    params.insert("table_name".to_string(), "employees".to_string());
    transformation.params = Some(params);
    transformation
}

fn pipeline_with_sql_query(query: &str) -> Pipeline {
    let mut pipeline = Pipeline::new();
    pipeline.original_df = employees().into_shared();
    pipeline.file_loaded = true;

    let mut node = Node::new("sql_query", "SQL Query");
    node.input_source = InputSource::Original;
    node.transformations.push(sql_query_transformation(query));
    pipeline.pipeline.push(node);

    pipeline
}

fn days_since_unix_epoch(year: i32, month: u32, day: u32) -> i32 {
    let epoch = NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid unix epoch date");
    let date = NaiveDate::from_ymd_opt(year, month, day).expect("valid test date");
    date.signed_duration_since(epoch).num_days() as i32
}

fn date_column_values(output: &DataFrame, column: &str) -> Vec<i32> {
    let today = must_ok(output.column(column), "date column should exist");
    assert_eq!(today.dtype(), &DataType::Date);
    today
        .date()
        .expect("column should be date values")
        .phys
        .into_no_null_iter()
        .collect()
}

#[test]
fn sql_query_current_date_uses_explicit_pipeline_timestamp_and_preserves_rows() {
    let fixed_now = Utc
        .with_ymd_and_hms(2026, 4, 29, 12, 34, 56)
        .single()
        .expect("fixed timestamp should be valid");
    let mut pipeline = pipeline_with_sql_query("SELECT name, CURRENT_DATE AS today FROM employees");

    let output = must_ok(
        reapply_node_transformations_at(&mut pipeline, 0, fixed_now),
        "SQL query transformation should run",
    )
    .expect("SQL query transformation should produce output");

    assert_eq!(output.height(), EMPLOYEE_COUNT);
    assert_eq!(output.width(), 2);

    let names: Vec<&str> = must_ok(output.column("name"), "name column should exist")
        .str()
        .expect("name column should be utf8")
        .iter()
        .flatten()
        .collect();
    assert_eq!(names, vec!["Alice", "Bob", "Carol", "Dave", "Eve"]);

    let expected_day = days_since_unix_epoch(2026, 4, 29);
    assert_eq!(
        date_column_values(&output, "today"),
        vec![expected_day; EMPLOYEE_COUNT]
    );
}

#[test]
fn lazy_transformation_executor_uses_supplied_execution_context_timestamp() {
    let fixed_now = Utc
        .with_ymd_and_hms(2031, 7, 8, 9, 10, 11)
        .single()
        .expect("fixed timestamp should be valid");
    let node = pipeline_with_sql_query("SELECT name, CURRENT_DATE AS today FROM employees")
        .pipeline
        .remove(0);
    let input = employees().into_shared();

    let output = must_ok(
        apply_node_transformations_lazy(&node, input, &ExecutionContext::new_at(fixed_now)),
        "lazy transformation executor should run",
    );

    assert_eq!(output.height(), EMPLOYEE_COUNT);
    let expected_day = days_since_unix_epoch(2031, 7, 8);
    assert_eq!(
        date_column_values(output.as_ref(), "today"),
        vec![expected_day; EMPLOYEE_COUNT]
    );
}
