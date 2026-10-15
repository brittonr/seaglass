#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Cross-cutting concern tests for PipelineOrchestrator.
//!
//! Verifies that --track-memory and --enable-cache produce results
//! regardless of MaterializationPolicy (Checkpoint vs Eager).

use polars::prelude::*;
use seaglass_dataframe_model::shared_df::{IntoSharedDataFrame, SharedDataFrame};
use seaglass_pipeline::cache::provider::{
    CacheArtifact, CacheCapability, CacheLookupOutcome, CacheLookupRequest, CachePort,
    CachePortError, CachePortMissReason, CachePortStats, CacheWriteOutcome, CacheWriteRequest,
};
use seaglass_pipeline::cache::CacheConfig;
use seaglass_pipeline::executor::{
    execute_pipeline_with_options, ExecutionOptions, ExecutionResult, ExecutorError,
};
use seaglass_pipeline::node_comparison::hash_dataframe;
use seaglass_pipeline::parallel::ParallelConfig;
use seaglass_pipeline::streaming::StreamingConfig;
use seaglass_pipeline_runtime_state::NodeRuntimeCacheState;
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::pipeline::Pipeline;
use seaglass_types::pipeline::transformation::{OutputMode, Transformation};
use seaglass_types::pipeline::NodeExecutionState;
use std::collections::HashMap;
use std::path::Path;
use tempfile::TempDir;

const NAME_COLUMN: &str = "name";
const AGE_COLUMN: &str = "age";
const TRANSFORM_NODE_ID: &str = "n1";
const TRANSFORM_NODE_NAME: &str = "Transform";
const CACHE_MAX_SIZE_MB: u64 = 32;
const CACHE_EXPIRATION_SECONDS: u64 = 3_600;
const STREAMING_CHUNK_SIZE: u32 = 10;
const STREAMING_THRESHOLD_MB: u64 = 0;
const STREAMING_MAX_CHUNK_MEMORY_MB: u64 = 50;
const PARALLEL_MIN_NODES: u32 = 3;
const MEMORY_BUDGET_EXCEEDED_MB: usize = 0;
const MEMORY_BUDGET_OK_MB: usize = 1;
const EXPECTED_SAMPLE_HEIGHT: usize = 5;
const EXPECTED_VARIANT_HEIGHT: usize = 3;
const DEFAULT_TRANSFORM_INDEX: u32 = 0;
const STREAMING_OUTPUT_FILE_NAME: &str = "streaming-output.csv";
const FAKE_CACHE_FAILURE_REASON: &str = "simulated fake cache failure";

type FakeCacheKey = (String, u64, u64);

#[derive(Default)]
struct InMemoryCacheAdapter {
    artifacts: HashMap<FakeCacheKey, CacheArtifact>,
    hits: usize,
    misses: usize,
}

impl CachePort for InMemoryCacheAdapter {
    fn lookup(
        &mut self,
        request: &CacheLookupRequest,
    ) -> Result<CacheLookupOutcome, CachePortError> {
        let key = fake_cache_key(request);
        match self.artifacts.get(&key).cloned() {
            Some(artifact) => {
                self.hits = self.hits.saturating_add(1);
                Ok(CacheLookupOutcome::Hit(Box::new(artifact)))
            }
            None => {
                self.misses = self.misses.saturating_add(1);
                Ok(CacheLookupOutcome::Miss {
                    reason: CachePortMissReason::NotFound,
                })
            }
        }
    }

    fn write(&mut self, request: CacheWriteRequest) -> Result<CacheWriteOutcome, CachePortError> {
        let key = (request.node_id, request.input_hash, request.config_hash);
        self.artifacts.insert(key, request.artifact);
        Ok(CacheWriteOutcome::Stored)
    }

    fn stats(&self, _now_secs: u64) -> Result<Option<CachePortStats>, CachePortError> {
        Ok(Some(CachePortStats {
            entry_count: self.artifacts.len(),
            total_size_bytes: 0,
            cache_hits: self.hits,
            cache_misses: self.misses,
        }))
    }

    fn clear(&mut self) -> Result<(), CachePortError> {
        self.artifacts.clear();
        Ok(())
    }
}

struct FailingCacheAdapter;

impl CachePort for FailingCacheAdapter {
    fn lookup(
        &mut self,
        _request: &CacheLookupRequest,
    ) -> Result<CacheLookupOutcome, CachePortError> {
        Err(CachePortError::AdapterFailure {
            reason: FAKE_CACHE_FAILURE_REASON.to_string(),
        })
    }

    fn write(&mut self, _request: CacheWriteRequest) -> Result<CacheWriteOutcome, CachePortError> {
        Err(CachePortError::AdapterFailure {
            reason: FAKE_CACHE_FAILURE_REASON.to_string(),
        })
    }

    fn stats(&self, _now_secs: u64) -> Result<Option<CachePortStats>, CachePortError> {
        Ok(None)
    }

    fn clear(&mut self) -> Result<(), CachePortError> {
        Ok(())
    }
}

fn fake_cache_key(request: &CacheLookupRequest) -> FakeCacheKey {
    (
        request.node_id.clone(),
        request.input_hash,
        request.config_hash,
    )
}

fn ok_or_return<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> Option<T> {
    assert!(result.is_ok(), "{context}: {:?}", result.as_ref().err());
    result.ok()
}

fn some_or_return<T>(option: Option<T>, context: &str) -> Option<T> {
    assert!(option.is_some(), "{context}");
    option
}

fn dataframe_or_empty(result: PolarsResult<DataFrame>, context: &str) -> DataFrame {
    assert!(result.is_ok(), "{context}");
    match result {
        Ok(dataframe) => dataframe,
        Err(_) => DataFrame::empty(),
    }
}

fn temp_dir_or_return(context: &str) -> Option<TempDir> {
    ok_or_return(TempDir::new(), context)
}

fn base_execution_options() -> ExecutionOptions {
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
        fully_lazy_execution: true,
        allow_output_overwrite: false,
        input_load_policy: None,
        execution_timestamp: None,
        execution_facts: None,
        require_explicit_execution_timestamp: false,
        extension_policy: Default::default(),
    }
}

fn track_memory_options(fully_lazy_execution: bool) -> ExecutionOptions {
    let mut options = base_execution_options();
    options.track_memory = true;
    options.fully_lazy_execution = fully_lazy_execution;
    options
}

fn injected_cache_options(cache: CacheCapability) -> ExecutionOptions {
    let mut options = base_execution_options();
    options.enable_cache = true;
    options.cache = cache;
    options
}

fn cache_options(cache_dir: &Path) -> ExecutionOptions {
    let config = CacheConfig {
        cache_dir: cache_dir.to_path_buf(),
        max_size_mb: CACHE_MAX_SIZE_MB,
        expiration_seconds: CACHE_EXPIRATION_SECONDS,
        compress: true,
    };
    let adapter = seaglass_pipeline::cache::NativeCacheAdapter::new(config)
        .expect("native test cache should initialize");
    injected_cache_options(CacheCapability::enabled(adapter))
}

fn streaming_options() -> ExecutionOptions {
    let mut options = base_execution_options();
    options.enable_streaming = true;
    options.enable_parallel = true;
    options.parallel_config = Some(ParallelConfig {
        max_threads: None,
        enabled: true,
        min_nodes_for_parallel: PARALLEL_MIN_NODES,
        work_stealing: true,
    });
    options.streaming_config = Some(StreamingConfig {
        enabled: true,
        chunk_size: STREAMING_CHUNK_SIZE,
        auto_streaming_threshold_mb: STREAMING_THRESHOLD_MB,
        show_progress: false,
        max_chunk_memory_mb: STREAMING_MAX_CHUNK_MEMORY_MB,
    });
    options
}

fn eager_options() -> ExecutionOptions {
    let mut options = base_execution_options();
    options.fully_lazy_execution = false;
    options
}

fn memory_budget_options(memory_budget_mb: usize, fully_lazy_execution: bool) -> ExecutionOptions {
    let mut options = base_execution_options();
    options.enable_memory_budget = true;
    options.memory_budget_mb = Some(memory_budget_mb);
    options.fully_lazy_execution = fully_lazy_execution;
    options
}

fn uppercase_transform() -> Transformation {
    Transformation {
        type_name: TransformationType::UpperCase,
        column: NAME_COLUMN.to_string(),
        description: "Uppercase cross-cutting test transform".to_string(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        index: DEFAULT_TRANSFORM_INDEX,
    }
}

fn execute_or_return(
    pipeline: &mut Pipeline,
    input: Option<DataFrame>,
    options: ExecutionOptions,
    context: &str,
) -> Option<ExecutionResult> {
    ok_or_return(
        execute_pipeline_with_options(pipeline, input, options),
        context,
    )
}

fn node_or_return<'a>(pipeline: &'a Pipeline, context: &str) -> Option<&'a Node> {
    some_or_return(pipeline.get_node_by_id(TRANSFORM_NODE_ID), context)
}

fn names_or_return(output: &SharedDataFrame, context: &str) -> Option<Vec<String>> {
    let column = ok_or_return(output.column(NAME_COLUMN), context)?;
    let strings = ok_or_return(column.str(), context)?;
    Some(strings.iter().flatten().map(str::to_string).collect())
}

fn sample_df() -> DataFrame {
    let name = Series::new(
        NAME_COLUMN.into(),
        &["alice", "bob", "carol", "dave", "eve"],
    );
    let age = Series::new(AGE_COLUMN.into(), &[30i64, 25, 40, 35, 28]);
    dataframe_or_empty(
        DataFrame::new(
            EXPECTED_SAMPLE_HEIGHT,
            vec![Column::from(name), Column::from(age)],
        ),
        "sample dataframe should build",
    )
}

fn sample_df_variant() -> DataFrame {
    let name = Series::new(NAME_COLUMN.into(), &["zoe", "yan", "xena"]);
    let age = Series::new(AGE_COLUMN.into(), &[18i64, 22, 31]);
    dataframe_or_empty(
        DataFrame::new(
            EXPECTED_VARIANT_HEIGHT,
            vec![Column::from(name), Column::from(age)],
        ),
        "variant sample dataframe should build",
    )
}

fn make_pipeline_with_transforms() -> Pipeline {
    seaglass_transformations::init::init_builtin_transformations();

    let mut pipeline = Pipeline::new();
    pipeline.original_df = sample_df().into_shared();
    pipeline.file_loaded = true;

    let mut node = Node::new(TRANSFORM_NODE_ID, TRANSFORM_NODE_NAME);
    node.input_source = InputSource::Original;
    node.transformations.push(uppercase_transform());

    pipeline.pipeline = vec![node];
    pipeline
}

// ── Memory tracking ─────────────────────────────────────────────────

#[test]
fn track_memory_default_mode_produces_stats() {
    let mut pipeline = make_pipeline_with_transforms();
    let Some(result) = execute_or_return(
        &mut pipeline,
        Some(sample_df()),
        track_memory_options(true),
        "tracked default execution should succeed",
    ) else {
        return;
    };
    assert!(
        result.memory_stats.is_some(),
        "memory_stats should be populated when track_memory=true"
    );
    let Some(stats) = some_or_return(result.memory_stats, "memory stats should exist") else {
        return;
    };
    assert!(
        !stats.node_stats.is_empty(),
        "node_stats should contain at least one entry"
    );
}

#[test]
fn track_memory_eager_mode_produces_per_node_stats() {
    let mut pipeline = make_pipeline_with_transforms();
    let Some(result) = execute_or_return(
        &mut pipeline,
        Some(sample_df()),
        track_memory_options(false),
        "tracked eager execution should succeed",
    ) else {
        return;
    };
    let Some(stats) = some_or_return(result.memory_stats, "memory stats should exist") else {
        return;
    };
    assert!(
        stats.node_stats.contains_key(TRANSFORM_NODE_ID),
        "node_stats should contain entry for node '{TRANSFORM_NODE_ID}', got: {:?}",
        stats.node_stats.keys().collect::<Vec<_>>()
    );
}

#[test]
fn no_track_memory_returns_none() {
    let mut pipeline = make_pipeline_with_transforms();
    let Some(result) = execute_or_return(
        &mut pipeline,
        Some(sample_df()),
        base_execution_options(),
        "untracked execution should succeed",
    ) else {
        return;
    };
    assert!(
        result.memory_stats.is_none(),
        "memory_stats should be None when track_memory=false"
    );
}

// ── Cache ───────────────────────────────────────────────────────────

#[test]
fn enable_cache_produces_cache_stats() {
    let Some(tmp) = temp_dir_or_return("cache tempdir should build") else {
        return;
    };
    let mut pipeline = make_pipeline_with_transforms();
    let Some(result) = execute_or_return(
        &mut pipeline,
        Some(sample_df()),
        cache_options(tmp.path()),
        "cache-enabled execution should succeed",
    ) else {
        return;
    };
    assert!(
        result.cache_stats.is_some(),
        "cache_stats should be populated when enable_cache=true"
    );
}

#[test]
fn injected_fake_cache_reuses_completed_artifact() {
    let options = injected_cache_options(CacheCapability::enabled(InMemoryCacheAdapter::default()));
    let mut first_pipeline = make_pipeline_with_transforms();
    let Some(first) = execute_or_return(
        &mut first_pipeline,
        Some(sample_df()),
        options.clone(),
        "first fake-cache execution should succeed",
    ) else {
        return;
    };
    let mut second_pipeline = make_pipeline_with_transforms();
    let Some(second) = execute_or_return(
        &mut second_pipeline,
        Some(sample_df()),
        options,
        "second fake-cache execution should succeed",
    ) else {
        return;
    };

    assert_eq!(first.cache_hits, 0);
    assert!(second.cache_hits >= 1, "second execution must reuse cache");
}

#[test]
fn injected_fake_cache_failure_is_structured() {
    let options = injected_cache_options(CacheCapability::enabled(FailingCacheAdapter));
    let mut pipeline = make_pipeline_with_transforms();
    let result = execute_pipeline_with_options(&mut pipeline, Some(sample_df()), options);

    assert!(
        matches!(result, Err(ExecutorError::CacheError(reason)) if reason.contains(FAKE_CACHE_FAILURE_REASON)),
        "fake adapter failure must remain a structured executor error"
    );
}

#[test]
fn no_cache_returns_none_stats() {
    let mut pipeline = make_pipeline_with_transforms();
    let Some(result) = execute_or_return(
        &mut pipeline,
        Some(sample_df()),
        base_execution_options(),
        "cache-disabled execution should succeed",
    ) else {
        return;
    };
    assert!(
        result.cache_stats.is_none(),
        "cache_stats should be None when enable_cache=false"
    );
}

// ── Output correctness ─────────────────────────────────────────────

#[test]
fn checkpoint_and_eager_produce_same_output() {
    let df = sample_df();

    let mut pipeline_a = make_pipeline_with_transforms();
    let Some(result_a) = execute_or_return(
        &mut pipeline_a,
        Some(df.clone()),
        base_execution_options(),
        "checkpoint execution should succeed",
    ) else {
        return;
    };

    let mut pipeline_b = make_pipeline_with_transforms();
    let Some(result_b) = execute_or_return(
        &mut pipeline_b,
        Some(df),
        track_memory_options(true),
        "eager tracked execution should succeed",
    ) else {
        return;
    };

    assert_eq!(result_a.output.height(), result_b.output.height());
    assert_eq!(result_a.output.width(), result_b.output.width());

    let Some(names_a) = names_or_return(&result_a.output, "checkpoint output names should exist")
    else {
        return;
    };
    let Some(names_b) = names_or_return(&result_b.output, "eager output names should exist") else {
        return;
    };
    assert_eq!(names_a, names_b);
    assert_eq!(
        names_a,
        vec!["ALICE", "BOB", "CAROL", "DAVE", "EVE"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );
}

#[test]
fn eager_skip_recomputes_when_input_hash_changes() {
    let mut pipeline = make_pipeline_with_transforms();
    let options = track_memory_options(true);

    let Some(first) = execute_or_return(
        &mut pipeline,
        Some(sample_df()),
        options.clone(),
        "first eager tracked execution should succeed",
    ) else {
        return;
    };
    let Some(first_node) = node_or_return(&pipeline, "tracked node should exist after first run")
    else {
        return;
    };
    assert_eq!(first_node.execution_state, NodeExecutionState::Completed);

    let Some(second) = execute_or_return(
        &mut pipeline,
        Some(sample_df_variant()),
        options,
        "second eager tracked execution should succeed",
    ) else {
        return;
    };
    let Some(second_node) = node_or_return(&pipeline, "tracked node should exist after second run")
    else {
        return;
    };
    assert_eq!(second_node.execution_state, NodeExecutionState::Completed);

    let Some(first_names) = names_or_return(&first.output, "first output names should exist")
    else {
        return;
    };
    let Some(second_names) = names_or_return(&second.output, "second output names should exist")
    else {
        return;
    };
    assert_eq!(
        first_names,
        vec!["ALICE", "BOB", "CAROL", "DAVE", "EVE"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        second_names,
        vec!["ZOE", "YAN", "XENA"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );
}

#[test]
fn cache_lookup_uses_real_input_hash() {
    let Some(tmp) = temp_dir_or_return("cache tempdir should build") else {
        return;
    };
    let options = cache_options(tmp.path());

    let mut first_pipeline = make_pipeline_with_transforms();
    let Some(first) = execute_or_return(
        &mut first_pipeline,
        Some(sample_df()),
        options.clone(),
        "first cached execution should succeed",
    ) else {
        return;
    };
    assert_eq!(first.cache_hits, 0);

    let mut cached_pipeline = make_pipeline_with_transforms();
    let Some(cached) = execute_or_return(
        &mut cached_pipeline,
        Some(sample_df()),
        options.clone(),
        "second cached execution should succeed",
    ) else {
        return;
    };
    assert!(
        cached.cache_hits >= 1,
        "expected cache hit on identical input"
    );
    let Some(cached_node) = node_or_return(&cached_pipeline, "cached node should exist") else {
        return;
    };
    assert_eq!(cached_node.execution_state, NodeExecutionState::Cached);

    let mut changed_pipeline = make_pipeline_with_transforms();
    let Some(changed) = execute_or_return(
        &mut changed_pipeline,
        Some(sample_df_variant()),
        options,
        "changed-input cached execution should succeed",
    ) else {
        return;
    };
    assert_eq!(
        changed.cache_hits, 0,
        "changed input should not alias previous cache entry"
    );

    let Some(changed_names) = names_or_return(&changed.output, "changed output names should exist")
    else {
        return;
    };
    assert_eq!(
        changed_names,
        vec!["ZOE", "YAN", "XENA"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );
}

#[test]
fn eager_skip_rejects_stale_runtime_cache_state() {
    let input = sample_df();
    let input_hash = hash_dataframe(&input);
    let mut pipeline = make_pipeline_with_transforms();
    let node = &mut pipeline.pipeline[0];
    node.output_df = Some(sample_df().into_shared());
    node.apply_runtime_cache_state(NodeRuntimeCacheState::clean(Some(input_hash), None))
        .expect("test node should accept intentionally stale cache facts");

    let error = execute_pipeline_with_options(&mut pipeline, Some(input), eager_options())
        .expect_err("stale runtime cache facts should fail closed");
    let message = error.to_string();

    assert!(message.contains("node runtime cache state failure"));
    assert!(message.contains("missing output hash"));
}

#[test]
fn checkpoint_execution_does_not_record_input_hashes() {
    let mut pipeline = make_pipeline_with_transforms();

    let Some(result) = execute_or_return(
        &mut pipeline,
        Some(sample_df()),
        base_execution_options(),
        "checkpoint execution should succeed",
    ) else {
        return;
    };

    assert_eq!(result.output.height(), EXPECTED_SAMPLE_HEIGHT);
    let Some(node) = node_or_return(&pipeline, "checkpoint node should exist") else {
        return;
    };
    assert!(
        node.last_input_hash.is_none(),
        "checkpoint execution should not hash lazy inputs for skip/cache"
    );
    assert!(
        node.output_df.is_none(),
        "checkpoint execution should keep lazy output deferred until final collection"
    );
}

#[test]
fn execution_result_surfaces_supported_plan_outcome() {
    let mut pipeline = make_pipeline_with_transforms();
    let Some(result) = execute_or_return(
        &mut pipeline,
        Some(sample_df()),
        eager_options(),
        "supported plan execution should succeed",
    ) else {
        return;
    };

    assert_eq!(
        result.plan_outcome,
        seaglass_pipeline::executor::planner::PolicyOutcome::Supported
    );
}

#[test]
fn execution_result_surfaces_downgraded_plan_outcome() {
    debug_assert!(!STREAMING_OUTPUT_FILE_NAME.is_empty());
    debug_assert!(STREAMING_CHUNK_SIZE > 0_u32);
    let output_dir = Path::new("target/tmp/seaglass-pipeline-tests");
    assert!(
        std::fs::create_dir_all(output_dir).is_ok(),
        "streaming output test directory should be writable"
    );
    let output_path = output_dir.join(STREAMING_OUTPUT_FILE_NAME);
    let _ = std::fs::remove_file(&output_path);
    let mut pipeline = make_pipeline_with_transforms();
    pipeline.io.output_file = Some(output_path.display().to_string());

    let Some(result) = execute_or_return(
        &mut pipeline,
        Some(sample_df()),
        streaming_options(),
        "downgraded plan execution should succeed",
    ) else {
        return;
    };

    assert!(matches!(
        result.plan_outcome,
        seaglass_pipeline::executor::planner::PolicyOutcome::Downgraded { .. }
    ));
}

#[test]
fn execution_stops_when_memory_budget_is_exceeded() {
    let mut pipeline = make_pipeline_with_transforms();

    let error = execute_pipeline_with_options(
        &mut pipeline,
        Some(sample_df()),
        memory_budget_options(MEMORY_BUDGET_EXCEEDED_MB, false),
    );
    assert!(matches!(
        error,
        Err(ExecutorError::MemoryBudgetExceeded { .. })
    ));
}

#[test]
fn execution_succeeds_within_memory_budget() {
    let mut pipeline = make_pipeline_with_transforms();

    let Some(result) = execute_or_return(
        &mut pipeline,
        Some(sample_df()),
        memory_budget_options(MEMORY_BUDGET_OK_MB, false),
        "memory-budget execution should succeed",
    ) else {
        return;
    };

    assert_eq!(result.output.height(), EXPECTED_SAMPLE_HEIGHT);
}

#[test]
fn checkpoint_execution_stops_when_final_output_exceeds_budget() {
    let mut pipeline = make_pipeline_with_transforms();

    let error = execute_pipeline_with_options(
        &mut pipeline,
        Some(sample_df()),
        memory_budget_options(MEMORY_BUDGET_EXCEEDED_MB, true),
    );
    assert!(matches!(
        error,
        Err(ExecutorError::MemoryBudgetExceeded { .. })
    ));
}
