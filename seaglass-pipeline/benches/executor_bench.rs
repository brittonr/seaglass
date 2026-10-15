#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Criterion benchmarks for pipeline execution.
//!
//! Measures wall-clock time of `execute_pipeline_with_options` at various row counts
//! and pipeline depths. All in-memory — no file I/O.

use chrono::{DateTime, TimeZone, Utc};
use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use polars::prelude::*;
use seaglass_pipeline::executor::{execute_pipeline_with_options, ExecutionOptions};
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;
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
const BENCHMARK_GROUP_STEPS: &str = "pipeline_execute_steps";
const BENCHMARK_NAME_TEN_STEPS: &str = "10_steps_100k_rows";
const BENCHMARK_SAMPLE_SIZE: usize = 10;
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

fn benchmark_execution_options() -> ExecutionOptions {
    ExecutionOptions {
        skip_unchanged: false,
        verbose: false,
        enable_cache: false,
        cache: Default::default(),
        enable_streaming: false,
        streaming_config: None,
        track_memory: false,
        enable_type_inference: false,
        dry_run: false,
        enable_memory_budget: false,
        memory_budget_mb: None,
        max_output_rows: None,
        max_output_estimated_bytes: None,
        enable_parallel: false,
        parallel_config: None,
        fully_lazy_execution: false,
        allow_output_overwrite: false,
        input_load_policy: None,
        execution_timestamp: Some(benchmark_execution_timestamp()),
        execution_facts: None,
        require_explicit_execution_timestamp: true,
        extension_policy: Default::default(),
    }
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

    let mut filter_node = Node::new(FILTER_NODE_ID, FILTER_NODE_LABEL);
    filter_node.input_source = InputSource::Original;
    filter_node.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_STR_0,
        params: None,
    })];

    let mut trim_node = Node::new(TRIM_NODE_ID, TRIM_NODE_LABEL);
    trim_node.input_source = InputSource::Node(FILTER_NODE_ID.to_string());
    trim_node.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_TRIM,
        column: COLUMN_STR_1,
        params: None,
    })];

    let mut round_node = Node::new(ROUND_NODE_ID, ROUND_NODE_LABEL);
    round_node.input_source = InputSource::Node(TRIM_NODE_ID.to_string());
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
        let mut node = Node::new(&node_id, &step_label);
        node.input_source = if index == 0 {
            InputSource::Original
        } else {
            InputSource::Node(format!("{NODE_PREFIX}{}", index.saturating_sub(1_usize)))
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

fn execute_benchmark_iteration(data_frame: &DataFrame, pipeline_builder: fn() -> Pipeline) {
    let mut pipeline = pipeline_builder();
    let result = execute_pipeline_with_options(
        &mut pipeline,
        Some(data_frame.clone()),
        benchmark_execution_options(),
    );
    assert!(
        result.is_ok(),
        "{PIPELINE_EXECUTION_CONTEXT}: {:?}",
        result.err()
    );
}

fn pipeline_row_count_benchmarks(c: &mut Criterion) {
    debug_assert!(!ROW_COUNTS.is_empty());
    debug_assert!(DEFAULT_COLUMN_COUNT > 0_u32);
    let mut group = c.benchmark_group(BENCHMARK_GROUP_ROWS);
    group.sample_size(BENCHMARK_SAMPLE_SIZE);

    for rows in ROW_COUNTS {
        let Some(data_frame) = generate_dataframe(FrameSpec {
            rows,
            cols: DEFAULT_COLUMN_COUNT,
            seed: DEFAULT_BENCHMARK_SEED,
        }) else {
            return;
        };
        group.bench_with_input(
            BenchmarkId::from_parameter(format!("{rows}_rows")),
            &rows,
            |benchmark, _| {
                benchmark.iter(|| execute_benchmark_iteration(&data_frame, build_3_step_pipeline));
            },
        );
    }

    group.finish();
}

fn pipeline_step_count_benchmark(c: &mut Criterion) {
    let mut group = c.benchmark_group(BENCHMARK_GROUP_STEPS);
    group.sample_size(BENCHMARK_SAMPLE_SIZE);

    let Some(data_frame) = generate_dataframe(FrameSpec {
        rows: ROWS_SMALL,
        cols: DEFAULT_COLUMN_COUNT,
        seed: DEFAULT_BENCHMARK_SEED,
    }) else {
        return;
    };
    group.bench_function(BENCHMARK_NAME_TEN_STEPS, |benchmark| {
        benchmark.iter(|| execute_benchmark_iteration(&data_frame, build_10_step_pipeline));
    });

    group.finish();
}

criterion_group!(
    benches,
    pipeline_row_count_benchmarks,
    pipeline_step_count_benchmark,
);
criterion_main!(benches);
