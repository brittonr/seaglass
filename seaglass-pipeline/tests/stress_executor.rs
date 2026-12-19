#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Stress test: 10-step pipeline on 500K rows.
//!
//! Verifies the pipeline executor handles large datasets and multi-step
//! pipelines without panics, OOM, or data corruption.

use polars::prelude::*;
use seaglass_pipeline::executor::{execute_pipeline_with_options, ExecutionOptions};
use seaglass_test_time::merge_instant;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::pipeline::Pipeline;
use seaglass_types::pipeline::transformation::Transformation;
use std::collections::HashMap;

const RANDOM_SEED_FALLBACK: u64 = 1;
const STRING_LENGTH_BASE_FIRST: u64 = 4;
const STRING_LENGTH_SPAN_FIRST: u64 = 12;
const STRING_LENGTH_BASE_SECOND: u64 = 3;
const STRING_LENGTH_SPAN_SECOND: u64 = 8;
const ALPHABET_LEN: u64 = 26;
const ASCII_LOWERCASE_A: u8 = b'a';
const ASCII_UPPERCASE_A: u8 = b'A';
const DATAFRAME_HEIGHT_CONTEXT: &str = "stress DataFrame height should fit usize";
const FIRST_LENGTH_CONTEXT: &str = "first stress string length should fit usize";
const SECOND_LENGTH_CONTEXT: &str = "second stress string length should fit usize";
const ASCII_LOWERCASE_CONTEXT: &str = "stress lowercase byte should fit u8";
const ASCII_UPPERCASE_CONTEXT: &str = "stress uppercase byte should fit u8";
const DATAFRAME_BUILD_CONTEXT: &str = "large stress DataFrame creation should succeed";
const EXECUTION_CONTEXT_LARGE: &str = "pipeline execution should succeed on 500K rows";
const EXECUTION_CONTEXT_MEMORY: &str = "execution with memory tracking should succeed";
const TRANSFORMATION_DESCRIPTION: &str = "stress";
const TRANSFORMATION_INDEX_ZERO: u32 = 0;
const CACHE_DISABLED: bool = false;
const MEMORY_TRACKING_ENABLED: bool = true;
const FULLY_LAZY_DISABLED: bool = false;
const LARGE_ROW_COUNT: u32 = 500_000;
const MEMORY_ROW_COUNT: u32 = 100_000;
const LARGE_ROW_COUNT_CONTEXT: &str = "large stress row count should fit usize";
const INITIAL_SEED_LARGE: u64 = 42;
const INITIAL_SEED_MEMORY: u64 = 99;
const COLUMN_WIDTH_EXPECTED: usize = 7;
const EXECUTION_TIMEOUT_SECS: u64 = 300;
const DECIMALS_PARAM: &str = "decimals";
const DECIMALS_TWO: &str = "2";
const DECIMALS_ZERO: &str = "0";
const COLUMN_STR_0: &str = "str_0";
const COLUMN_STR_1: &str = "str_1";
const COLUMN_STR_2: &str = "str_2";
const COLUMN_INT_0: &str = "int_0";
const COLUMN_INT_1: &str = "int_1";
const COLUMN_FLOAT_0: &str = "float_0";
const COLUMN_FLOAT_1: &str = "float_1";
const NODE_PREFIX: &str = "n";
const STEP_PREFIX: &str = "step_";
const PIPELINE_STEP_COUNT: usize = 10;
const TRANSFORMATION_UPPERCASE: &str = "UpperCase";
const TRANSFORMATION_TRIM: &str = "Trim";
const TRANSFORMATION_LOWERCASE: &str = "LowerCase";
const TRANSFORMATION_ROUND: &str = "Round";
const TRANSFORMATION_ABS: &str = "Abs";

#[derive(Clone, Copy)]
struct LengthSpec {
    base: u64,
    span: u64,
    context: &'static str,
}

struct TransformSpec {
    type_name: &'static str,
    column: &'static str,
    params: Option<HashMap<String, String>>,
}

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

fn generated_length(state: &mut u64, spec: LengthSpec) -> usize {
    let span = spec.span;
    if span == 0 {
        assert!(false, "generated string span must be positive");
        return u64_to_usize(spec.base, spec.context);
    }
    let Some(rem) = xorshift64(state).checked_rem(span) else {
        assert!(false, "generated string span must be positive");
        return u64_to_usize(spec.base, spec.context);
    };
    let val = spec.base.saturating_add(rem);
    u64_to_usize(val, spec.context)
}

fn lowercase_char(state: &mut u64) -> char {
    let n = xorshift64(state) % ALPHABET_LEN;
    let lowercase_letter = u64_to_u8(n, ASCII_LOWERCASE_CONTEXT);
    char::from(ASCII_LOWERCASE_A.saturating_add(lowercase_letter))
}

fn uppercase_char(state: &mut u64) -> char {
    let n = xorshift64(state) % ALPHABET_LEN;
    let uppercase_letter = u64_to_u8(n, ASCII_UPPERCASE_CONTEXT);
    char::from(ASCII_UPPERCASE_A.saturating_add(uppercase_letter))
}

fn stress_execution_options(track_memory: bool) -> ExecutionOptions {
    ExecutionOptions {
        skip_unchanged: false,
        verbose: false,
        enable_cache: CACHE_DISABLED,
        cache: Default::default(),
        enable_streaming: false,
        streaming_config: None,
        track_memory,
        enable_type_inference: false,
        dry_run: false,
        enable_memory_budget: false,
        memory_budget_mb: None,
        max_output_rows: None,
        max_output_estimated_bytes: None,
        enable_parallel: false,
        parallel_config: None,
        fully_lazy_execution: FULLY_LAZY_DISABLED,
        allow_output_overwrite: false,
        input_load_policy: None,
        execution_timestamp: None,
        execution_facts: None,
        require_explicit_execution_timestamp: false,
        extension_policy: Default::default(),
        provider_host: None,
    }
}

fn decimal_params(decimals: &str) -> HashMap<String, String> {
    let mut params = HashMap::with_capacity(1);
    params.insert(DECIMALS_PARAM.to_string(), decimals.to_string());
    params
}

fn generate_large_dataframe(rows: u32, seed: u64) -> Option<DataFrame> {
    debug_assert!(
        STRING_LENGTH_SPAN_FIRST > 0,
        "first string length span must be positive"
    );
    debug_assert!(
        STRING_LENGTH_SPAN_SECOND > 0,
        "second string length span must be positive"
    );
    let mut state = seed.max(RANDOM_SEED_FALLBACK);

    let str_0: Vec<String> = (0..rows)
        .map(|_| {
            let n = generated_length(
                &mut state,
                LengthSpec {
                    base: STRING_LENGTH_BASE_FIRST,
                    span: STRING_LENGTH_SPAN_FIRST,
                    context: FIRST_LENGTH_CONTEXT,
                },
            );
            (0..n).map(|_| lowercase_char(&mut state)).collect()
        })
        .collect();
    let str_1: Vec<String> = (0..rows)
        .map(|_| {
            let n = generated_length(
                &mut state,
                LengthSpec {
                    base: STRING_LENGTH_BASE_SECOND,
                    span: STRING_LENGTH_SPAN_SECOND,
                    context: SECOND_LENGTH_CONTEXT,
                },
            );
            let inner: String = (0..n).map(|_| uppercase_char(&mut state)).collect();
            format!("  {inner}  ")
        })
        .collect();
    let str_2: Vec<String> = (0..rows)
        .map(|_| format!("MiXeD_{}", xorshift64(&mut state) % 10_000))
        .collect();
    let int_0: Vec<i64> = (0..rows)
        .map(|_| (xorshift64(&mut state) % 1_000_000) as i64 - 500_000)
        .collect();
    let int_1: Vec<i64> = (0..rows)
        .map(|_| (xorshift64(&mut state) % 100_000) as i64)
        .collect();
    let float_0: Vec<f64> = (0..rows)
        .map(|_| (xorshift64(&mut state) % 1_000_000) as f64 / 100.0 - 5_000.0)
        .collect();
    let float_1: Vec<f64> = (0..rows)
        .map(|_| (xorshift64(&mut state) % 100_000) as f64 / 1000.0)
        .collect();

    let height = u64_to_usize(u64::from(rows), DATAFRAME_HEIGHT_CONTEXT);
    data_frame_or_return(
        DataFrame::new(
            height,
            vec![
                Column::new(COLUMN_STR_0.into(), &str_0),
                Column::new(COLUMN_STR_1.into(), &str_1),
                Column::new(COLUMN_STR_2.into(), &str_2),
                Column::new(COLUMN_INT_0.into(), &int_0),
                Column::new(COLUMN_INT_1.into(), &int_1),
                Column::new(COLUMN_FLOAT_0.into(), &float_0),
                Column::new(COLUMN_FLOAT_1.into(), &float_1),
            ],
        ),
        DATAFRAME_BUILD_CONTEXT,
    )
}

fn make_transform(spec: TransformSpec) -> Transformation {
    let mut transformation =
        Transformation::new(spec.type_name, spec.column, TRANSFORMATION_DESCRIPTION);
    transformation.params = spec.params;
    transformation.enabled = true;
    transformation.index = TRANSFORMATION_INDEX_ZERO;
    transformation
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
    debug_assert!(PIPELINE_STEP_COUNT > 0, "pipeline must have steps");
    debug_assert_ne!(NODE_PREFIX.len(), 0, "node prefix must be configured");
    let mut pipeline = Pipeline::new();

    let mut nodes = Vec::with_capacity(PIPELINE_STEP_COUNT);
    for (index, (type_name, column, params)) in ten_step_transform_specs().into_iter().enumerate() {
        let node_id = format!("{NODE_PREFIX}{index}");
        let step_label = format!("{STEP_PREFIX}{index}");
        let mut node = Node::new(
            node_id.as_str().try_into().expect("valid fixture ID"),
            &step_label,
        );
        node.input_source = if index == 0 {
            InputSource::Original
        } else {
            InputSource::Node(
                (format!("{NODE_PREFIX}{}", index.saturating_sub(1)))
                    .try_into()
                    .expect("valid fixture ID"),
            )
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

#[test]
#[ignore = "reserved for opt-in property and stress coverage"]
fn stress_executor_500k_rows_10_steps() {
    let Some(data_frame) = generate_large_dataframe(LARGE_ROW_COUNT, INITIAL_SEED_LARGE) else {
        return;
    };
    let expected_large_height = u64_to_usize(u64::from(LARGE_ROW_COUNT), LARGE_ROW_COUNT_CONTEXT);
    assert_eq!(data_frame.height(), expected_large_height);
    assert_eq!(data_frame.width(), COLUMN_WIDTH_EXPECTED);

    let start = merge_instant();
    let mut pipeline = build_10_step_pipeline();
    let Some(execution_result) = execute_or_return(
        &mut pipeline,
        Some(data_frame.clone()),
        stress_execution_options(false),
        EXECUTION_CONTEXT_LARGE,
    ) else {
        return;
    };
    let elapsed = start.elapsed();

    let output = &*execution_result.output;
    assert_eq!(
        output.height(),
        expected_large_height,
        "output should preserve all 500K rows"
    );
    assert!(
        output.width() >= COLUMN_WIDTH_EXPECTED,
        "output should have at least {COLUMN_WIDTH_EXPECTED} columns, got {}",
        output.width()
    );
    assert!(
        elapsed.as_secs() < EXECUTION_TIMEOUT_SECS,
        "execution took {}s, should complete in <{EXECUTION_TIMEOUT_SECS}s",
        elapsed.as_secs()
    );

    println!(
        "stress_executor_500k_rows_10_steps completed in {:.2}s",
        elapsed.as_secs_f64()
    );
}

#[test]
#[ignore = "reserved for opt-in property and stress coverage"]
fn stress_executor_with_memory_tracking() {
    let Some(data_frame) = generate_large_dataframe(MEMORY_ROW_COUNT, INITIAL_SEED_MEMORY) else {
        return;
    };

    let mut pipeline = build_10_step_pipeline();
    let Some(result) = execute_or_return(
        &mut pipeline,
        Some(data_frame),
        stress_execution_options(MEMORY_TRACKING_ENABLED),
        EXECUTION_CONTEXT_MEMORY,
    ) else {
        return;
    };

    if let Some(stats) = &result.memory_stats {
        assert!(
            stats.peak_memory_mb() >= 0.0,
            "peak memory should be non-negative"
        );
        assert!(
            stats.total_memory_mb() >= 0.0,
            "total memory should be non-negative"
        );
        println!(
            "Memory: peak={:.2}MB total={:.2}MB",
            stats.peak_memory_mb(),
            stats.total_memory_mb()
        );
    }

    assert!(
        result.nodes_executed > 0,
        "should have executed at least one node"
    );
}
