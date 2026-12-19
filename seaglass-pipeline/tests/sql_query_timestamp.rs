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
use seaglass_pipeline::executor::transformation_executor::apply_node_transformations_lazy;
use seaglass_pipeline::executor::{
    execute_nodes_in_order_at, execute_pipeline_with_options, reapply_node_transformations_at,
    ExecutionOptions,
};
use seaglass_pipeline::lazy_execution::ExecutionContext;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::pipeline::Pipeline;
use seaglass_types::pipeline::transformation::Transformation;
use std::collections::HashMap;

const EMPLOYEE_COUNT: usize = 5;
// Keep the 2026 entry valid when explicitly replaying at the 2027 timestamp.
const CACHE_TTL_ACROSS_TEST_YEARS_SECONDS: u64 = 2 * 365 * 24 * 60 * 60;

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

    let mut node = Node::new(
        ("sql_query").try_into().expect("valid fixture ID"),
        "SQL Query",
    );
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

#[test]
fn pre_epoch_sql_timestamp_runs_without_cache_storage() {
    let timestamp = Utc
        .with_ymd_and_hms(1965, 4, 29, 12, 34, 56)
        .single()
        .expect("pre-epoch timestamp should be valid");
    for fully_lazy_execution in [false, true] {
        let mut pipeline =
            pipeline_with_sql_query("SELECT name, CURRENT_DATE AS today FROM employees");
        let result = must_ok(
            execute_pipeline_with_options(
                &mut pipeline,
                None,
                ExecutionOptions {
                    fully_lazy_execution,
                    execution_timestamp: Some(timestamp),
                    ..ExecutionOptions::default()
                },
            ),
            "pre-epoch SQL execution without cache should succeed",
        );
        assert_eq!(
            date_column_values(&result.output, "today"),
            vec![days_since_unix_epoch(1965, 4, 29); EMPLOYEE_COUNT],
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn pre_epoch_clock_sql_runs_when_configured_cache_is_unused() {
    use seaglass_pipeline::cache::provider::CacheCapability;
    use seaglass_pipeline::cache::{CacheConfig, NativeCacheAdapter};

    let directory = tempfile::tempdir().expect("cache directory should exist");
    let cache = CacheCapability::enabled(
        NativeCacheAdapter::new(CacheConfig {
            cache_dir: directory.path().join("cache"),
            max_size_mb: 16,
            expiration_seconds: 3600,
            compress: false,
        })
        .expect("native cache should initialize"),
    );
    let mut pipeline = pipeline_with_sql_query("SELECT name, CURRENT_DATE AS today FROM employees");
    let result = must_ok(
        execute_pipeline_with_options(
            &mut pipeline,
            None,
            ExecutionOptions {
                enable_cache: true,
                cache,
                fully_lazy_execution: false,
                execution_timestamp: Some(
                    Utc.with_ymd_and_hms(1965, 4, 29, 12, 34, 56)
                        .single()
                        .expect("pre-epoch timestamp should be valid"),
                ),
                ..ExecutionOptions::default()
            },
        ),
        "clock SQL must not require cache TTL timestamp when cache is bypassed",
    );
    assert_eq!(
        date_column_values(&result.output, "today"),
        vec![days_since_unix_epoch(1965, 4, 29); EMPLOYEE_COUNT],
    );
}

#[test]
fn eager_execution_recomputes_unchanged_input_when_skip_disabled() {
    let mut pipeline = pipeline_with_sql_query("SELECT name, CURRENT_DATE AS today FROM employees");
    let run_at = |pipeline: &mut Pipeline, year| {
        let execution_timestamp = Utc
            .with_ymd_and_hms(year, 4, 29, 12, 34, 56)
            .single()
            .expect("fixed execution timestamp should be valid");
        let options = ExecutionOptions {
            fully_lazy_execution: false,
            skip_unchanged: false,
            execution_timestamp: Some(execution_timestamp),
            ..ExecutionOptions::default()
        };
        must_ok(
            execute_pipeline_with_options(pipeline, None, options),
            "eager SQL query should execute",
        )
        .output
    };

    let first = run_at(&mut pipeline, 2026);
    assert_eq!(
        date_column_values(&first, "today"),
        vec![days_since_unix_epoch(2026, 4, 29); EMPLOYEE_COUNT]
    );
    let recomputed = run_at(&mut pipeline, 2027);
    assert_eq!(
        date_column_values(&recomputed, "today"),
        vec![days_since_unix_epoch(2027, 4, 29); EMPLOYEE_COUNT],
        "skip_unchanged=false must rerun a node even with unchanged input"
    );
}

#[test]
fn clock_sql_recomputes_when_in_memory_skip_is_enabled() {
    let mut pipeline = pipeline_with_sql_query("SELECT name, CURRENT_DATE AS today FROM employees");
    for year in [2026, 2027] {
        let options = ExecutionOptions {
            skip_unchanged: true,
            fully_lazy_execution: false,
            execution_timestamp: Some(
                Utc.with_ymd_and_hms(year, 4, 29, 12, 34, 56)
                    .single()
                    .expect("valid execution timestamp"),
            ),
            ..ExecutionOptions::default()
        };
        let result = must_ok(
            execute_pipeline_with_options(&mut pipeline, None, options),
            "clock SQL query should execute",
        );
        assert_eq!(
            date_column_values(&result.output, "today"),
            vec![days_since_unix_epoch(year, 4, 29); EMPLOYEE_COUNT],
            "clock SQL output must reflect this run's explicit timestamp"
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn clock_sql_recomputes_across_disk_cache_runs() {
    use seaglass_pipeline::cache::provider::CacheCapability;
    use seaglass_pipeline::cache::{CacheConfig, NativeCacheAdapter};

    let directory = tempfile::tempdir().expect("cache directory should exist");
    let cache = CacheCapability::enabled(
        NativeCacheAdapter::new(CacheConfig {
            cache_dir: directory.path().join("cache"),
            max_size_mb: 16,
            expiration_seconds: CACHE_TTL_ACROSS_TEST_YEARS_SECONDS,
            compress: false,
        })
        .expect("native cache should initialize"),
    );
    for year in [2026, 2027] {
        let mut pipeline =
            pipeline_with_sql_query("SELECT name, CURRENT_DATE AS today FROM employees");
        let options = ExecutionOptions {
            enable_cache: true,
            cache: cache.clone(),
            skip_unchanged: false,
            fully_lazy_execution: false,
            execution_timestamp: Some(
                Utc.with_ymd_and_hms(year, 4, 29, 12, 34, 56)
                    .single()
                    .expect("valid execution timestamp"),
            ),
            ..ExecutionOptions::default()
        };
        let result = must_ok(
            execute_pipeline_with_options(&mut pipeline, None, options),
            "clock SQL query should execute with disk cache enabled",
        );
        assert_eq!(
            date_column_values(&result.output, "today"),
            vec![days_since_unix_epoch(year, 4, 29); EMPLOYEE_COUNT],
            "disk cache must not replay an earlier run's date"
        );
    }
}

fn pipeline_with_clock_reading_join() -> Pipeline {
    let mut pipeline =
        pipeline_with_sql_query("SELECT name, CURRENT_DATE AS right_date FROM employees");
    let mut left = Node::new("left".try_into().expect("valid fixture ID"), "Left");
    left.input_source = InputSource::Original;
    let mut right = pipeline.pipeline.remove(0);
    right.id = "right".try_into().expect("valid fixture ID");
    let mut joined = Node::new("joined".try_into().expect("valid fixture ID"), "Joined");
    joined.input_source = InputSource::Node("left".try_into().expect("valid fixture ID"));
    joined.join_source = Some(InputSource::Node(
        "right".try_into().expect("valid fixture ID"),
    ));
    let mut join = Transformation::new("Join", "*", "join employees to dated rows");
    join.enabled = true;
    join.params = Some(HashMap::from([
        ("join_type".to_string(), "inner".to_string()),
        ("left_on".to_string(), r#"["name"]"#.to_string()),
        ("right_on".to_string(), r#"["name"]"#.to_string()),
    ]));
    joined.transformations.push(join);
    pipeline.pipeline = vec![left, right, joined];
    pipeline
}

#[test]
fn eager_skip_invalidates_join_when_right_input_changes() {
    let mut pipeline = pipeline_with_clock_reading_join();
    for year in [2026, 2027] {
        let result = must_ok(
            execute_pipeline_with_options(
                &mut pipeline,
                None,
                ExecutionOptions {
                    skip_unchanged: true,
                    fully_lazy_execution: false,
                    execution_timestamp: Some(
                        Utc.with_ymd_and_hms(year, 4, 29, 12, 34, 56)
                            .single()
                            .expect("valid execution timestamp"),
                    ),
                    ..ExecutionOptions::default()
                },
            ),
            "eager join should execute",
        );
        assert_eq!(
            date_column_values(&result.output, "right_date"),
            vec![days_since_unix_epoch(year, 4, 29); EMPLOYEE_COUNT],
            "joined output must use this run's right input",
        );
    }
}

#[test]
fn public_dag_join_tracks_right_input_content() {
    use seaglass_pipeline::cache::port::CacheCapability;

    let mut pipeline = pipeline_with_clock_reading_join();
    let mut outputs = HashMap::new();
    let mut options = ExecutionOptions::default();
    options.skip_unchanged = true;
    for year in [2026, 2027] {
        must_ok(
            execute_nodes_in_order_at(
                &mut pipeline,
                &mut outputs,
                &CacheCapability::disabled(),
                &mut None,
                &options,
                Utc.with_ymd_and_hms(year, 4, 29, 12, 34, 56)
                    .single()
                    .expect("valid execution timestamp"),
            ),
            "public DAG join should execute",
        );
        let joined = pipeline
            .pipeline
            .last()
            .and_then(|node| node.output_df.as_ref())
            .expect("join output should be retained");
        assert_eq!(
            date_column_values(joined, "right_date"),
            vec![days_since_unix_epoch(year, 4, 29); EMPLOYEE_COUNT],
            "public DAG join must track changed right rows",
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn disk_cache_invalidates_join_when_right_input_changes() {
    use seaglass_pipeline::cache::provider::CacheCapability;
    use seaglass_pipeline::cache::{CacheConfig, NativeCacheAdapter};

    let directory = tempfile::tempdir().expect("cache directory should exist");
    let cache = CacheCapability::enabled(
        NativeCacheAdapter::new(CacheConfig {
            cache_dir: directory.path().join("cache"),
            max_size_mb: 16,
            expiration_seconds: CACHE_TTL_ACROSS_TEST_YEARS_SECONDS,
            compress: false,
        })
        .expect("native cache should initialize"),
    );
    for year in [2026, 2027] {
        let mut pipeline = pipeline_with_clock_reading_join();
        let result = must_ok(
            execute_pipeline_with_options(
                &mut pipeline,
                None,
                ExecutionOptions {
                    enable_cache: true,
                    cache: cache.clone(),
                    fully_lazy_execution: false,
                    execution_timestamp: Some(
                        Utc.with_ymd_and_hms(year, 4, 29, 12, 34, 56)
                            .single()
                            .expect("valid execution timestamp"),
                    ),
                    ..ExecutionOptions::default()
                },
            ),
            "disk-cached join should execute",
        );
        assert_eq!(
            date_column_values(&result.output, "right_date"),
            vec![days_since_unix_epoch(year, 4, 29); EMPLOYEE_COUNT],
            "disk-cached joined output must use this run's right input",
        );
    }
}

fn pipeline_with_clock_reading_additional_table() -> Pipeline {
    let mut pipeline =
        pipeline_with_sql_query("SELECT name, CURRENT_DATE AS right_date FROM employees");
    let mut right = pipeline.pipeline.remove(0);
    right.id = "right".try_into().expect("valid fixture ID");
    let mut left = Node::new("left".try_into().expect("valid fixture ID"), "Left");
    left.input_source = InputSource::Original;
    let mut query = Node::new(
        "query".try_into().expect("valid fixture ID"),
        "Multi-table SQL",
    );
    query.input_source = InputSource::Node("left".try_into().expect("valid fixture ID"));
    let mut sql = sql_query_transformation(
        "SELECT e.name, r.right_date FROM employees e JOIN dated r ON e.name = r.name",
    );
    sql.params.as_mut().expect("SQL params").insert(
        "additional_tables".to_string(),
        r#"{"dated":"right"}"#.to_string(),
    );
    query.transformations.push(sql);
    pipeline.pipeline = vec![right, left, query];
    pipeline
}

#[test]
fn eager_skip_invalidates_sql_additional_table_when_source_changes() {
    let mut pipeline = pipeline_with_clock_reading_additional_table();
    for year in [2026, 2027] {
        let result = must_ok(
            execute_pipeline_with_options(
                &mut pipeline,
                None,
                ExecutionOptions {
                    skip_unchanged: true,
                    fully_lazy_execution: false,
                    execution_timestamp: Some(
                        Utc.with_ymd_and_hms(year, 4, 29, 12, 34, 56)
                            .single()
                            .expect("valid execution timestamp"),
                    ),
                    ..ExecutionOptions::default()
                },
            ),
            "eager multi-table SQL should execute",
        );
        assert_eq!(
            date_column_values(&result.output, "right_date"),
            vec![days_since_unix_epoch(year, 4, 29); EMPLOYEE_COUNT],
            "SQL output must use this run's additional table",
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn disk_cache_invalidates_sql_additional_table_when_source_changes() {
    use seaglass_pipeline::cache::provider::CacheCapability;
    use seaglass_pipeline::cache::{CacheConfig, NativeCacheAdapter};

    let directory = tempfile::tempdir().expect("cache directory should exist");
    let cache = CacheCapability::enabled(
        NativeCacheAdapter::new(CacheConfig {
            cache_dir: directory.path().join("cache"),
            max_size_mb: 16,
            expiration_seconds: CACHE_TTL_ACROSS_TEST_YEARS_SECONDS,
            compress: false,
        })
        .expect("native cache should initialize"),
    );
    for year in [2026, 2027] {
        let mut pipeline = pipeline_with_clock_reading_additional_table();
        let result = must_ok(
            execute_pipeline_with_options(
                &mut pipeline,
                None,
                ExecutionOptions {
                    enable_cache: true,
                    cache: cache.clone(),
                    fully_lazy_execution: false,
                    execution_timestamp: Some(
                        Utc.with_ymd_and_hms(year, 4, 29, 12, 34, 56)
                            .single()
                            .expect("valid execution timestamp"),
                    ),
                    ..ExecutionOptions::default()
                },
            ),
            "disk-cached multi-table SQL should execute",
        );
        assert_eq!(
            date_column_values(&result.output, "right_date"),
            vec![days_since_unix_epoch(year, 4, 29); EMPLOYEE_COUNT],
            "disk-cached SQL output must use this run's additional table",
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn deterministic_sql_keeps_disk_cache_hit_and_result_values() {
    use seaglass_pipeline::cache::provider::CacheCapability;
    use seaglass_pipeline::cache::{CacheConfig, NativeCacheAdapter};

    let directory = tempfile::tempdir().expect("cache directory should exist");
    let cache = CacheCapability::enabled(
        NativeCacheAdapter::new(CacheConfig {
            cache_dir: directory.path().join("cache"),
            max_size_mb: 16,
            expiration_seconds: CACHE_TTL_ACROSS_TEST_YEARS_SECONDS,
            compress: false,
        })
        .expect("native cache should initialize"),
    );
    for (year, expected_hits) in [(2026, 0), (2027, 1)] {
        let mut pipeline = pipeline_with_sql_query("SELECT name, salary FROM employees");
        let result = must_ok(
            execute_pipeline_with_options(
                &mut pipeline,
                None,
                ExecutionOptions {
                    enable_cache: true,
                    cache: cache.clone(),
                    fully_lazy_execution: false,
                    execution_timestamp: Some(
                        Utc.with_ymd_and_hms(year, 4, 29, 12, 34, 56)
                            .single()
                            .expect("valid execution timestamp"),
                    ),
                    ..ExecutionOptions::default()
                },
            ),
            "deterministic SQL should execute with disk cache enabled",
        );
        let salaries: Vec<i64> =
            must_ok(result.output.column("salary"), "salary column should exist")
                .i64()
                .expect("salary should be integer")
                .into_no_null_iter()
                .collect();
        assert_eq!(salaries, vec![80_000, 95_000, 60_000, 70_000, 110_000]);
        assert_eq!(result.cache_hits, expected_hits);
    }
}

#[test]
fn a_failing_sql_step_names_the_node_it_ran_in() {
    let timestamp = Utc
        .with_ymd_and_hms(2026, 1, 2, 3, 4, 5)
        .single()
        .expect("fixed timestamp should be valid");
    for fully_lazy_execution in [false, true] {
        let mut pipeline = pipeline_with_sql_query("SELECT nosuch FROM employees");
        let error = execute_pipeline_with_options(
            &mut pipeline,
            None,
            ExecutionOptions {
                fully_lazy_execution,
                execution_timestamp: Some(timestamp),
                ..ExecutionOptions::default()
            },
        )
        .expect_err("an unknown column fails the SQL step");
        let message = error.to_string();
        assert!(
            message.contains("while running node 'sql_query', transformation 1: SQL query failed"),
            "lazy={fully_lazy_execution}: {message}"
        );
    }
}

#[test]
fn a_lazy_step_that_fails_at_collect_names_its_node() {
    let mut pipeline = pipeline_with_sql_query("SELECT name FROM employees");
    let mut upper = Transformation::new("UpperCase", "nosuch", "missing column");
    upper.enabled = true;
    upper.index = 0;
    pipeline.pipeline[0].transformations = vec![upper];
    let error = execute_pipeline_with_options(&mut pipeline, None, ExecutionOptions::default())
        .expect_err("an unknown column fails when the node output is collected");
    let message = error.to_string();
    assert!(message.contains("node 'sql_query'"), "{message}");
}
