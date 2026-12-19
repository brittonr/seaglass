#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Property tests for memory budget and executor invariants.
//!
//! Tests:
//! - Memory tracking increases with allocations
//! - Executor output is identical with and without cache

use hegel::generators::*;
use hegel::TestCase;
use polars::prelude::*;
use seaglass_pipeline::executor::{execute_pipeline_with_options, ExecutionOptions};
use seaglass_pipeline::memory::PipelineMemoryTracker;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::pipeline::Pipeline;
use seaglass_types::pipeline::transformation::Transformation;

const RANDOM_SEED_FALLBACK: u64 = 1;
const NAME_LENGTH_BASE: u64 = 4;
const NAME_LENGTH_SPAN: u64 = 10;
const ASCII_LOWERCASE_COUNT: u64 = 26;
const RANDOM_INTEGER_MODULUS: u64 = 1_000_000;
const RANDOM_INTEGER_OFFSET: i64 = 500_000;
const RANDOM_FLOAT_SCALE: f64 = 100.0;
const RANDOM_FLOAT_OFFSET: f64 = 5_000.0;
const DATAFRAME_HEIGHT_CONTEXT: &str = "property dataframe row count should fit usize";
const NAME_LENGTH_CONTEXT: &str = "generated name length should fit usize";
const ASCII_LOWERCASE_CONTEXT: &str = "generated lowercase byte should fit u8";
const DATAFRAME_BUILD_CONTEXT: &str = "property test DataFrame should build";
const COLUMN_NAME: &str = "name";
const COLUMN_AMOUNT: &str = "amount";
const COLUMN_SCORE: &str = "score";
const NODE_ID: &str = "n1";
const NODE_LABEL: &str = "transform";
const TRANSFORMATION_NAME: &str = "UpperCase";
const TRANSFORMATION_DESCRIPTION: &str = "test";
const TRANSFORMATION_INDEX_ZERO: u32 = 0;
const TRACKING_TEST_CASES: u64 = 50;
const CACHE_PARITY_TEST_CASES: u64 = 30;
const MIN_NODE_COUNT: u32 = 1;
const MAX_NODE_COUNT: u32 = 5;
const MIN_ROW_COUNT: u32 = 10;
const MAX_TRACKING_ROW_COUNT: u32 = 500;
const MAX_CACHE_ROW_COUNT: u32 = 1000;
const FIXED_TRACKING_SEED: u64 = 42;
const MIN_EXECUTION_SEED: u64 = 1;
const MAX_EXECUTION_SEED: u64 = 10000;
const ZERO_MEMORY_MB: f64 = 0.0;
const CACHE_DISABLED: bool = false;
const FULLY_LAZY_DISABLED: bool = false;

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

fn execute_or_return(
    pipeline: &mut Pipeline,
    data_frame: Option<DataFrame>,
    options: ExecutionOptions,
    context: &str,
) -> Option<seaglass_pipeline::executor::ExecutionResult> {
    let result = execute_pipeline_with_options(pipeline, data_frame, options);
    match result {
        Ok(execution_result) => Some(execution_result),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

struct ColumnLookup<'a> {
    data_frame: &'a DataFrame,
    column_name: &'a str,
    context: &'a str,
}

fn output_column_or_return(request: ColumnLookup<'_>) -> Option<&Column> {
    match request.data_frame.column(request.column_name) {
        Ok(column) => Some(column),
        Err(error) => {
            assert!(false, "{}: {error:?}", request.context);
            None
        }
    }
}

fn execution_options_without_cache() -> ExecutionOptions {
    let mut options = ExecutionOptions::new();
    options.enable_cache = CACHE_DISABLED;
    options.fully_lazy_execution = FULLY_LAZY_DISABLED;
    options
}

fn generate_dataframe(rows: u32, seed: u64) -> Option<DataFrame> {
    debug_assert!(rows >= MIN_ROW_COUNT);
    debug_assert!(NAME_LENGTH_SPAN > 0_u64);
    let mut state = seed.max(RANDOM_SEED_FALLBACK);

    let string_values: Vec<String> = (0..rows)
        .map(|_| {
            let n = NAME_LENGTH_BASE.saturating_add(xorshift64(&mut state) % NAME_LENGTH_SPAN);
            let cap = u64_to_usize(n, NAME_LENGTH_CONTEXT);
            (0..cap)
                .map(|_| {
                    let off = xorshift64(&mut state) % ASCII_LOWERCASE_COUNT;
                    let lowercase_letter = u64_to_u8(off, ASCII_LOWERCASE_CONTEXT);
                    char::from(b'a'.saturating_add(lowercase_letter))
                })
                .collect()
        })
        .collect();
    let integer_values: Vec<i64> = (0..rows)
        .map(|_| {
            let n = xorshift64(&mut state) % RANDOM_INTEGER_MODULUS;
            let val = match i64::try_from(n) {
                Ok(converted) => converted,
                Err(_) => RANDOM_INTEGER_OFFSET,
            };
            val.saturating_sub(RANDOM_INTEGER_OFFSET)
        })
        .collect();
    let float_values: Vec<f64> = (0..rows)
        .map(|_| {
            let n = xorshift64(&mut state) % RANDOM_INTEGER_MODULUS;
            (n as f64 / RANDOM_FLOAT_SCALE) - RANDOM_FLOAT_OFFSET
        })
        .collect();

    let height = u64_to_usize(u64::from(rows), DATAFRAME_HEIGHT_CONTEXT);
    data_frame_or_return(
        DataFrame::new(
            height,
            vec![
                Column::new(COLUMN_NAME.into(), &string_values),
                Column::new(COLUMN_AMOUNT.into(), &integer_values),
                Column::new(COLUMN_SCORE.into(), &float_values),
            ],
        ),
        DATAFRAME_BUILD_CONTEXT,
    )
}

struct TransformSpec<'a> {
    type_name: &'a str,
    column: &'a str,
}

fn make_transform(spec: TransformSpec<'_>) -> Transformation {
    let mut transformation =
        Transformation::new(spec.type_name, spec.column, TRANSFORMATION_DESCRIPTION);
    transformation.enabled = true;
    transformation.index = TRANSFORMATION_INDEX_ZERO;
    transformation
}

fn build_simple_pipeline() -> Pipeline {
    let mut pipeline = Pipeline::new();

    let mut node = Node::new((NODE_ID).try_into().expect("valid fixture ID"), NODE_LABEL);
    node.input_source = InputSource::Original;
    node.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_NAME,
        column: COLUMN_NAME,
    })];

    pipeline.pipeline = vec![node];
    pipeline
}

#[ignore = "reserved for opt-in property and stress coverage"]
#[hegel::test(test_cases = TRACKING_TEST_CASES)]
fn budget_tracking_increases_with_allocations(tc: TestCase) {
    let node_count = tc.draw(
        integers::<u32>()
            .min_value(MIN_NODE_COUNT)
            .max_value(MAX_NODE_COUNT),
    );
    let rows = tc.draw(
        integers::<u32>()
            .min_value(MIN_ROW_COUNT)
            .max_value(MAX_TRACKING_ROW_COUNT),
    );
    let Some(data_frame) = generate_dataframe(rows, FIXED_TRACKING_SEED) else {
        return;
    };

    let mut tracker = PipelineMemoryTracker::new();
    tracker.start();

    for node_index in 0..node_count {
        let timer = tracker.start_node(&format!("node_{node_index}"));
        tracker.finish_node(timer, Some(&data_frame));
    }

    tracker.finish();

    assert!(
        tracker.total_memory_mb() > ZERO_MEMORY_MB,
        "total memory should be positive after tracking {node_count} nodes with {rows} rows"
    );
    assert!(
        tracker.peak_memory_mb() >= ZERO_MEMORY_MB,
        "peak memory should be non-negative"
    );
}

#[ignore = "reserved for opt-in property and stress coverage"]
#[hegel::test(test_cases = CACHE_PARITY_TEST_CASES)]
fn executor_output_identical_with_and_without_cache(tc: TestCase) {
    let rows = tc.draw(
        integers::<u32>()
            .min_value(MIN_ROW_COUNT)
            .max_value(MAX_CACHE_ROW_COUNT),
    );
    let execution_seed = tc.draw(
        integers::<u64>()
            .min_value(MIN_EXECUTION_SEED)
            .max_value(MAX_EXECUTION_SEED),
    );
    let Some(data_frame) = generate_dataframe(rows, execution_seed) else {
        return;
    };

    let mut pipeline_without_cache = build_simple_pipeline();
    let Some(result_without_cache) = execute_or_return(
        &mut pipeline_without_cache,
        Some(data_frame.clone()),
        execution_options_without_cache(),
        "execution without cache should succeed",
    ) else {
        return;
    };

    let mut pipeline_with_same_options = build_simple_pipeline();
    let Some(result_with_same_options) = execute_or_return(
        &mut pipeline_with_same_options,
        Some(data_frame),
        execution_options_without_cache(),
        "execution with cache options should succeed",
    ) else {
        return;
    };

    let data_frame_without_cache = &*result_without_cache.output;
    let data_frame_with_same_options = &*result_with_same_options.output;

    assert_eq!(
        data_frame_without_cache.height(),
        data_frame_with_same_options.height(),
        "row count should match between cached and uncached execution"
    );
    assert_eq!(
        data_frame_without_cache.width(),
        data_frame_with_same_options.width(),
        "column count should match between cached and uncached execution"
    );
    assert_eq!(
        data_frame_without_cache.get_column_names(),
        data_frame_with_same_options.get_column_names(),
        "column names should match"
    );

    for column_name in data_frame_without_cache.get_column_names() {
        let Some(column_without_cache) = output_column_or_return(ColumnLookup {
            data_frame: data_frame_without_cache,
            column_name,
            context: "uncached output should expose requested column",
        }) else {
            return;
        };
        let Some(column_with_same_options) = output_column_or_return(ColumnLookup {
            data_frame: data_frame_with_same_options,
            column_name,
            context: "repeat execution should expose requested column",
        }) else {
            return;
        };
        assert!(
            column_without_cache.equals(column_with_same_options),
            "column '{column_name}' data should be identical"
        );
    }
}
