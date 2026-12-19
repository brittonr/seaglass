#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Criterion benchmarks for pipeline execution.
//!
//! Measures wall-clock time of `execute_pipeline_with_options` at various row counts
//! and pipeline depths in the default (checkpoint) and eager materialization modes,
//! next to the same transformation expressions run as one raw Polars plan and the
//! DataFrame content digest. All in-memory — no file I/O.

use chrono::{DateTime, TimeZone, Utc};
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use seaglass_pipeline::executor::{ExecutionOptions, execute_pipeline_with_options};
use seaglass_pipeline::transformation_bridge::{
    execute_transformation_expr_at, try_init_transformations,
};
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::{Node, dataframe_content_digest};
use seaglass_types::pipeline::pipeline::Pipeline;
use seaglass_types::pipeline::transformation::Transformation;
use std::collections::HashMap;

const RANDOM_SEED_FALLBACK: u64 = 1;
const STRING_LENGTH_BASE: u64 = 4;
const STRING_LENGTH_SPAN: u64 = 17;
const ASCII_LOWERCASE_COUNT: u64 = 26;
const COLUMN_KIND_DIVISOR: u32 = 4;
const BOOLEAN_VALUE_DIVISOR: u64 = 2;
const RANDOM_NUMBER_MODULUS: u64 = 1_000_000;
const RANDOM_INTEGER_OFFSET: i64 = 500_000;
const RANDOM_FLOAT_SCALE: f64 = 100.0;
const RANDOM_FLOAT_OFFSET: f64 = 5_000.0;
const ASCII_LOWERCASE_CONTEXT: &str = "benchmark lowercase byte should fit u8";
const STRING_LENGTH_CONTEXT: &str = "benchmark string length should fit usize";
const COLUMN_CAPACITY_CONTEXT: &str = "benchmark column count should fit usize";
const DATAFRAME_HEIGHT_CONTEXT: &str = "benchmark row count should fit usize";
const DATAFRAME_BUILD_CONTEXT: &str = "benchmark DataFrame creation should succeed";
const PIPELINE_EXECUTION_CONTEXT: &str = "pipeline execution failed in benchmark";
const TRANSFORMATION_DESCRIPTION: &str = "bench";
const TRANSFORMATION_INDEX_ZERO: u32 = 0;
const DECIMALS_PARAM: &str = "decimals";
const DECIMALS_TWO: &str = "2";
const DECIMALS_ZERO: &str = "0";
const BENCHMARK_GROUP_ROWS: &str = "pipeline_execute_rows";
const BENCHMARK_GROUP_EAGER_ROWS: &str = "pipeline_execute_eager_rows";
const BENCHMARK_GROUP_POLARS_ROWS: &str = "polars_baseline_rows";
const BENCHMARK_GROUP_STEPS: &str = "pipeline_execute_steps";
const BENCHMARK_GROUP_DIGEST: &str = "dataframe_content_digest";
const BENCHMARK_NAME_TEN_STEPS: &str = "10_steps_100k_rows";
const BENCHMARK_NAME_TEN_STEPS_EAGER: &str = "10_steps_100k_rows_eager";
const BENCHMARK_NAME_TEN_STEPS_POLARS: &str = "10_steps_100k_rows_polars_baseline";
const BENCHMARK_SAMPLE_SIZE: usize = 10;
const POLARS_BASELINE_CONTEXT: &str = "raw Polars baseline failed in benchmark";
const EXPRESSION_BUILD_CONTEXT: &str = "benchmark transformation expression should build";
const REGISTRY_INIT_CONTEXT: &str = "transformation registry should initialize";
const DIGEST_CONTEXT: &str = "benchmark DataFrame digest should succeed";
const DEFAULT_COLUMN_COUNT: u32 = 10;
const DEFAULT_BENCHMARK_SEED: u64 = 42;
const ROWS_SMALL: u32 = 100_000;
const ROWS_MEDIUM: u32 = 500_000;
const ROWS_LARGE: u32 = 1_000_000;
const ROW_COUNTS: [u32; 3] = [ROWS_SMALL, ROWS_MEDIUM, ROWS_LARGE];
const PIPELINE_NODE_COUNT_TEN: usize = 10;
const STRING_PREFIX: &str = "str_";
const INTEGER_PREFIX: &str = "int_";
const FLOAT_PREFIX: &str = "float_";
const BOOL_PREFIX: &str = "bool_";
const STEP_PREFIX: &str = "step_";
const NODE_PREFIX: &str = "n";
const FILTER_NODE_ID: &str = "n1";
const FILTER_NODE_LABEL: &str = "filter";
const TRIM_NODE_ID: &str = "n2";
const TRIM_NODE_LABEL: &str = "trim";
const ROUND_NODE_ID: &str = "n3";
const ROUND_NODE_LABEL: &str = "round";
const COLUMN_STR_0: &str = "str_0";
const COLUMN_STR_1: &str = "str_1";
const COLUMN_STR_2: &str = "str_2";
const COLUMN_FLOAT_0: &str = "float_0";
const COLUMN_FLOAT_1: &str = "float_1";
const COLUMN_INT_0: &str = "int_0";
const COLUMN_INT_1: &str = "int_1";
const TRANSFORMATION_UPPERCASE: &str = "UpperCase";
const TRANSFORMATION_TRIM: &str = "Trim";
const TRANSFORMATION_LOWERCASE: &str = "LowerCase";
const TRANSFORMATION_ROUND: &str = "Round";
const TRANSFORMATION_ABS: &str = "Abs";

fn xorshift64(state: &mut u64) -> u64 {
    let mut next_state = *state;
    next_state ^= next_state << 13;
    next_state ^= next_state >> 7;
    next_state ^= next_state << 17;
    *state = next_state;
    next_state
}

fn u64_to_usize(value: u64, context: &str) -> usize {
    match usize::try_from(value) {
        Ok(converted) => converted,
        Err(error) => {
            assert!(false, "{context}: {error}");
            0
        }
    }
}

fn u64_to_u8(value: u64, context: &str) -> u8 {
    match u8::try_from(value) {
        Ok(converted) => converted,
        Err(error) => {
            assert!(false, "{context}: {error}");
            0
        }
    }
}

fn data_frame_or_return(result: PolarsResult<DataFrame>, context: &str) -> Option<DataFrame> {
    match result {
        Ok(data_frame) => Some(data_frame),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn benchmark_execution_timestamp() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0)
        .single()
        .expect("fixed benchmark execution timestamp is valid")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MaterializationMode {
    /// `ExecutionOptions::new()` default: fused lazy chain, collected at checkpoints.
    Default,
    /// `fully_lazy_execution = false`: every node is materialized (also forced by
    /// cache and memory tracking).
    Eager,
}

fn benchmark_execution_options(mode: MaterializationMode) -> ExecutionOptions {
    let mut options = ExecutionOptions::new();
    options.fully_lazy_execution = mode == MaterializationMode::Default;
    options.execution_timestamp = Some(benchmark_execution_timestamp());
    options.require_explicit_execution_timestamp = true;
    options
}

fn decimal_params(decimals: &str) -> HashMap<String, String> {
    let mut params = HashMap::with_capacity(1);
    params.insert(DECIMALS_PARAM.to_string(), decimals.to_string());
    params
}

fn generated_string_length(state: &mut u64) -> usize {
    let n = STRING_LENGTH_BASE.saturating_add(xorshift64(state) % STRING_LENGTH_SPAN);
    u64_to_usize(n, STRING_LENGTH_CONTEXT)
}

fn lowercase_char(state: &mut u64) -> char {
    let off = xorshift64(state) % ASCII_LOWERCASE_COUNT;
    let lowercase_letter = u64_to_u8(off, ASCII_LOWERCASE_CONTEXT);
    char::from(b'a'.saturating_add(lowercase_letter))
}

struct FrameSpec {
    rows: u32,
    cols: u32,
    seed: u64,
}

fn generate_dataframe(spec: FrameSpec) -> Option<DataFrame> {
    debug_assert!(spec.rows > 0_u32);
    debug_assert!(spec.cols > 0_u32);
    let bool_cols = spec.cols / COLUMN_KIND_DIVISOR;
    let float_cols = spec.cols / COLUMN_KIND_DIVISOR;
    let int_cols = spec.cols / COLUMN_KIND_DIVISOR;
    let str_cols = spec
        .cols
        .saturating_sub(bool_cols)
        .saturating_sub(float_cols)
        .saturating_sub(int_cols);

    let cap = u64_to_usize(u64::from(spec.cols), COLUMN_CAPACITY_CONTEXT);
    let mut columns: Vec<Column> = Vec::with_capacity(cap);
    let mut state = spec.seed.max(RANDOM_SEED_FALLBACK);

    for column_index in 0..str_cols {
        let name = format!("{STRING_PREFIX}{column_index}");
        let values: Vec<String> = (0..spec.rows)
            .map(|_| {
                let cap = generated_string_length(&mut state);
                (0..cap).map(|_| lowercase_char(&mut state)).collect()
            })
            .collect();
        columns.push(Column::new(name.into(), &values));
    }
    for column_index in 0..int_cols {
        let name = format!("{INTEGER_PREFIX}{column_index}");
        let values: Vec<i64> = (0..spec.rows)
            .map(|_| {
                let n = xorshift64(&mut state) % RANDOM_NUMBER_MODULUS;
                let val = match i64::try_from(n) {
                    Ok(converted) => converted,
                    Err(_) => RANDOM_INTEGER_OFFSET,
                };
                val.saturating_sub(RANDOM_INTEGER_OFFSET)
            })
            .collect();
        columns.push(Column::new(name.into(), &values));
    }
    for column_index in 0..float_cols {
        let name = format!("{FLOAT_PREFIX}{column_index}");
        let values: Vec<f64> = (0..spec.rows)
            .map(|_| {
                let n = xorshift64(&mut state) % RANDOM_NUMBER_MODULUS;
                (n as f64 / RANDOM_FLOAT_SCALE) - RANDOM_FLOAT_OFFSET
            })
            .collect();
        columns.push(Column::new(name.into(), &values));
    }
    for column_index in 0..bool_cols {
        let name = format!("{BOOL_PREFIX}{column_index}");
        let values: Vec<bool> = (0..spec.rows)
            .map(|_| xorshift64(&mut state) % BOOLEAN_VALUE_DIVISOR == 0_u64)
            .collect();
        columns.push(Column::new(name.into(), &values));
    }

    let height = u64_to_usize(u64::from(spec.rows), DATAFRAME_HEIGHT_CONTEXT);
    data_frame_or_return(DataFrame::new(height, columns), DATAFRAME_BUILD_CONTEXT)
}

struct TransformSpec {
    type_name: &'static str,
    column: &'static str,
    params: Option<HashMap<String, String>>,
}

fn make_transform(spec: TransformSpec) -> Transformation {
    let mut transformation =
        Transformation::new(spec.type_name, spec.column, TRANSFORMATION_DESCRIPTION);
    transformation.params = spec.params;
    transformation.enabled = true;
    transformation.index = TRANSFORMATION_INDEX_ZERO;
    transformation
}

fn build_3_step_pipeline() -> Pipeline {
    debug_assert!(!FILTER_NODE_ID.is_empty());
    debug_assert!(!COLUMN_STR_0.is_empty());
    let mut pipeline = Pipeline::new();

    let mut filter_node = Node::new((FILTER_NODE_ID).try_into().expect("valid fixture ID"), FILTER_NODE_LABEL);
    filter_node.input_source = InputSource::Original;
    filter_node.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_STR_0,
        params: None,
    })];

    let mut trim_node = Node::new((TRIM_NODE_ID).try_into().expect("valid fixture ID"), TRIM_NODE_LABEL);
    trim_node.input_source = InputSource::Node((FILTER_NODE_ID.to_string()).try_into().expect("valid fixture ID"));
    trim_node.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_TRIM,
        column: COLUMN_STR_1,
        params: None,
    })];

    let mut round_node = Node::new((ROUND_NODE_ID).try_into().expect("valid fixture ID"), ROUND_NODE_LABEL);
    round_node.input_source = InputSource::Node((TRIM_NODE_ID.to_string()).try_into().expect("valid fixture ID"));
    round_node.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_ROUND,
        column: COLUMN_FLOAT_0,
        params: Some(decimal_params(DECIMALS_TWO)),
    })];

    pipeline.pipeline = vec![filter_node, trim_node, round_node];
    pipeline
}

fn ten_step_transform_specs() -> Vec<(&'static str, &'static str, Option<HashMap<String, String>>)>
{
    vec![
        (TRANSFORMATION_UPPERCASE, COLUMN_STR_0, None),
        (TRANSFORMATION_TRIM, COLUMN_STR_1, None),
        (TRANSFORMATION_LOWERCASE, COLUMN_STR_2, None),
        (
            TRANSFORMATION_ROUND,
            COLUMN_FLOAT_0,
            Some(decimal_params(DECIMALS_TWO)),
        ),
        (TRANSFORMATION_ABS, COLUMN_INT_0, None),
        (TRANSFORMATION_UPPERCASE, COLUMN_STR_0, None),
        (TRANSFORMATION_TRIM, COLUMN_STR_1, None),
        (
            TRANSFORMATION_ROUND,
            COLUMN_FLOAT_1,
            Some(decimal_params(DECIMALS_ZERO)),
        ),
        (TRANSFORMATION_LOWERCASE, COLUMN_STR_2, None),
        (TRANSFORMATION_ABS, COLUMN_INT_1, None),
    ]
}

fn build_10_step_pipeline() -> Pipeline {
    debug_assert!(!NODE_PREFIX.is_empty());
    let specs = ten_step_transform_specs();
    debug_assert_eq!(specs.len(), PIPELINE_NODE_COUNT_TEN);
    let mut pipeline = Pipeline::new();

    let mut nodes = Vec::with_capacity(PIPELINE_NODE_COUNT_TEN);
    for (index, (type_name, column, params)) in specs.into_iter().enumerate() {
        let node_id = format!("{NODE_PREFIX}{index}");
        let step_label = format!("{STEP_PREFIX}{index}");
        let mut node = Node::new(node_id.as_str().try_into().expect("valid fixture ID"), &step_label);
        node.input_source = if index == 0 {
            InputSource::Original
        } else {
            InputSource::Node((format!("{NODE_PREFIX}{}", index.saturating_sub(1_usize))).try_into().expect("valid fixture ID"))
        };
        node.transformations = vec![make_transform(TransformSpec {
            type_name,
            column,
            params,
        })];
        nodes.push(node);
    }

    pipeline.pipeline = nodes;
    pipeline
}

fn execute_benchmark_iteration(
    data_frame: &DataFrame,
    pipeline_builder: fn() -> Pipeline,
    mode: MaterializationMode,
) {
    let mut pipeline = pipeline_builder();
    let result = execute_pipeline_with_options(
        &mut pipeline,
        Some(data_frame.clone()),
        benchmark_execution_options(mode),
    );
    assert!(
        result.is_ok(),
        "{PIPELINE_EXECUTION_CONTEXT}: {:?}",
        result.err()
    );
}

/// Build the exact expressions Seaglass applies for each transformation, once.
fn pipeline_expressions(pipeline: &Pipeline) -> Vec<Expr> {
    let init = try_init_transformations();
    assert!(init.is_ok(), "{REGISTRY_INIT_CONTEXT}: {:?}", init.err());
    let now_utc = benchmark_execution_timestamp();
    let mut expressions = Vec::new();
    for node in &pipeline.pipeline {
        for transformation in &node.transformations {
            let expression = execute_transformation_expr_at(transformation, now_utc);
            assert!(
                expression.is_ok(),
                "{EXPRESSION_BUILD_CONTEXT}: {:?}",
                expression.err()
            );
            if let Ok(expression) = expression {
                expressions.push(expression.alias(transformation.column.as_str()));
            }
        }
    }
    debug_assert!(!expressions.is_empty());
    expressions
}

/// Raw Polars lower bound: the same expressions as one fused plan, one collect.
fn polars_baseline_iteration(data_frame: &DataFrame, expressions: &[Expr]) {
    let mut lazy_frame = data_frame.clone().lazy();
    for expression in expressions {
        lazy_frame = lazy_frame.with_columns([expression.clone()]);
    }
    let result = lazy_frame.collect_in_memory();
    assert!(
        result.is_ok(),
        "{POLARS_BASELINE_CONTEXT}: {:?}",
        result.err()
    );
}

fn benchmark_frame(rows: u32) -> Option<DataFrame> {
    generate_dataframe(FrameSpec {
        rows,
        cols: DEFAULT_COLUMN_COUNT,
        seed: DEFAULT_BENCHMARK_SEED,
    })
}

fn pipeline_rows_group(c: &mut Criterion, group_name: &str, mode: MaterializationMode) {
    debug_assert!(!ROW_COUNTS.is_empty());
    debug_assert!(DEFAULT_COLUMN_COUNT > 0_u32);
    let mut group = c.benchmark_group(group_name);
    group.sample_size(BENCHMARK_SAMPLE_SIZE);

    for rows in ROW_COUNTS {
        let Some(data_frame) = benchmark_frame(rows) else {
            return;
        };
        group.bench_with_input(
            BenchmarkId::from_parameter(format!("{rows}_rows")),
            &rows,
            |benchmark, _| {
                benchmark.iter(|| {
                    execute_benchmark_iteration(&data_frame, build_3_step_pipeline, mode);
                });
            },
        );
    }

    group.finish();
}

fn pipeline_row_count_benchmarks(c: &mut Criterion) {
    pipeline_rows_group(c, BENCHMARK_GROUP_ROWS, MaterializationMode::Default);
}

fn pipeline_eager_row_count_benchmarks(c: &mut Criterion) {
    pipeline_rows_group(c, BENCHMARK_GROUP_EAGER_ROWS, MaterializationMode::Eager);
}

fn polars_baseline_row_count_benchmarks(c: &mut Criterion) {
    let expressions = pipeline_expressions(&build_3_step_pipeline());
    let mut group = c.benchmark_group(BENCHMARK_GROUP_POLARS_ROWS);
    group.sample_size(BENCHMARK_SAMPLE_SIZE);

    for rows in ROW_COUNTS {
        let Some(data_frame) = benchmark_frame(rows) else {
            return;
        };
        group.bench_with_input(
            BenchmarkId::from_parameter(format!("{rows}_rows")),
            &rows,
            |benchmark, _| {
                benchmark.iter(|| polars_baseline_iteration(&data_frame, &expressions));
            },
        );
    }

    group.finish();
}

fn pipeline_step_count_benchmark(c: &mut Criterion) {
    let mut group = c.benchmark_group(BENCHMARK_GROUP_STEPS);
    group.sample_size(BENCHMARK_SAMPLE_SIZE);

    let Some(data_frame) = benchmark_frame(ROWS_SMALL) else {
        return;
    };
    group.bench_function(BENCHMARK_NAME_TEN_STEPS, |benchmark| {
        benchmark.iter(|| {
            execute_benchmark_iteration(
                &data_frame,
                build_10_step_pipeline,
                MaterializationMode::Default,
            );
        });
    });
    group.bench_function(BENCHMARK_NAME_TEN_STEPS_EAGER, |benchmark| {
        benchmark.iter(|| {
            execute_benchmark_iteration(
                &data_frame,
                build_10_step_pipeline,
                MaterializationMode::Eager,
            );
        });
    });
    let expressions = pipeline_expressions(&build_10_step_pipeline());
    group.bench_function(BENCHMARK_NAME_TEN_STEPS_POLARS, |benchmark| {
        benchmark.iter(|| polars_baseline_iteration(&data_frame, &expressions));
    });

    group.finish();
}

fn dataframe_digest_benchmark(c: &mut Criterion) {
    let mut group = c.benchmark_group(BENCHMARK_GROUP_DIGEST);
    group.sample_size(BENCHMARK_SAMPLE_SIZE);

    let Some(data_frame) = benchmark_frame(ROWS_LARGE) else {
        return;
    };
    group.bench_with_input(
        BenchmarkId::from_parameter(format!("{ROWS_LARGE}_rows")),
        &ROWS_LARGE,
        |benchmark, _| {
            benchmark.iter(|| {
                let digest = dataframe_content_digest(&data_frame);
                assert!(digest.is_ok(), "{DIGEST_CONTEXT}: {:?}", digest.err());
            });
        },
    );

    group.finish();
}

criterion_group!(
    benches,
    pipeline_row_count_benchmarks,
    pipeline_eager_row_count_benchmarks,
    polars_baseline_row_count_benchmarks,
    pipeline_step_count_benchmark,
    dataframe_digest_benchmark,
);
criterion_main!(benches);
