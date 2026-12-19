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
        provider_host: None,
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

    let mut node = Node::new(
        (TRANSFORM_NODE_ID).try_into().expect("valid fixture ID"),
        TRANSFORM_NODE_NAME,
    );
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
    assert_ne!(
        stats.node_stats.len(),
        0,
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
fn rejected_cache_provenance_counts_as_a_miss() {
    let tmp = TempDir::new().expect("cache tempdir");
    let cache_dir = tmp.path().join("cache");
    let mut first_pipeline = make_pipeline_with_transforms();
    first_pipeline.io.delimiter = ",".to_string();
    let mut options = cache_options(&cache_dir);
    options.fully_lazy_execution = false;
    let first = execute_pipeline_with_options(&mut first_pipeline, Some(sample_df()), options)
        .expect("first execution should write the cache entry");
    assert_eq!(first.cache_hits, 0);

    // Same node behavior and input, different pipeline `io`: the lookup key matches and the
    // stored pipeline fingerprint does not, so the entry is rejected as a miss and the node
    // runs instead of replaying.
    let mut second_pipeline = make_pipeline_with_transforms();
    second_pipeline.io.delimiter = "semicolon".to_string();
    let mut options = cache_options(&cache_dir);
    options.fully_lazy_execution = false;
    let second = execute_pipeline_with_options(&mut second_pipeline, Some(sample_df()), options)
        .expect("rejected replay should recompute");
    assert_eq!(second.cache_hits, 0);
    assert_eq!(second.cache_misses, 1);
    assert!(second.output.equals_missing(&first.output));

    // The rejected run replaces the entry, so the same pipeline now replays.
    let mut third_pipeline = make_pipeline_with_transforms();
    third_pipeline.io.delimiter = "semicolon".to_string();
    let mut options = cache_options(&cache_dir);
    options.fully_lazy_execution = false;
    let third = execute_pipeline_with_options(&mut third_pipeline, Some(sample_df()), options)
        .expect("replaced entry should replay");
    assert!(third.cache_hits >= 1, "healed entry must replay");
    assert!(third.output.equals_missing(&first.output));
}

#[test]
fn native_eager_cache_recomputes_and_repairs_malformed_parquet() {
    let tmp = TempDir::new().expect("cache tempdir");
    let cache_dir = tmp.path().join("cache");
    let mut first_pipeline = make_pipeline_with_transforms();
    let mut options = cache_options(&cache_dir);
    options.fully_lazy_execution = false;
    let first = execute_pipeline_with_options(&mut first_pipeline, Some(sample_df()), options)
        .expect("first execution should write native cache");
    assert_eq!(first.cache_hits, 0);

    let artifact_path = std::fs::read_dir(&cache_dir)
        .expect("cache directory should exist")
        .map(|entry| entry.expect("cache entry").path())
        .find(|path| path.extension().is_some_and(|ext| ext == "parquet"))
        .expect("native cache should write a parquet artifact");
    let mut valid_pipeline = make_pipeline_with_transforms();
    let valid = execute_pipeline_with_options(&mut valid_pipeline, Some(sample_df()), {
        let mut options = cache_options(&cache_dir);
        options.fully_lazy_execution = false;
        options
    })
    .expect("valid native artifact should replay");
    assert!(valid.cache_hits > 0);

    std::fs::write(&artifact_path, b"not valid parquet bytes").expect("corrupt cache artifact");
    let mut repair_pipeline = make_pipeline_with_transforms();
    let mut options = cache_options(&cache_dir);
    options.fully_lazy_execution = false;
    let repaired = execute_pipeline_with_options(&mut repair_pipeline, Some(sample_df()), options)
        .expect("malformed native cache artifact should recompute");
    assert_eq!(repaired.cache_hits, 0);
    assert_eq!(repaired.cache_misses, 1);
    assert!(repaired.output.equals_missing(&first.output));
    assert_eq!(
        &std::fs::read(&artifact_path).expect("repaired artifact")[..4],
        b"PAR1"
    );

    let mut replay_pipeline = make_pipeline_with_transforms();
    let mut options = cache_options(&cache_dir);
    options.fully_lazy_execution = false;
    let replayed = execute_pipeline_with_options(&mut replay_pipeline, Some(sample_df()), options)
        .expect("healed artifact should replay");
    assert!(replayed.cache_hits > 0);

    // A valid Parquet signature with undecodable Thrift metadata must also
    // trigger recomputation rather than an operational cache error.
    std::fs::write(&artifact_path, b"PAR1xxxx\x04\0\0\0PAR1")
        .expect("replace cache artifact with malformed metadata");
    let mut metadata_pipeline = make_pipeline_with_transforms();
    let mut options = cache_options(&cache_dir);
    options.fully_lazy_execution = false;
    let decoded = execute_pipeline_with_options(&mut metadata_pipeline, Some(sample_df()), options)
        .expect("undecodable native cache metadata should recompute");
    assert_eq!(decoded.cache_hits, 0);
    assert!(decoded.output.equals_missing(&first.output));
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
    let mut options = track_memory_options(true);
    options.skip_unchanged = true;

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

fn register_mapping_for_replay_test() {
    static MAPPING_REGISTRY: std::sync::Once = std::sync::Once::new();
    MAPPING_REGISTRY.call_once(|| {
        seaglass_transformations::init::init_builtin_transformations();
        seaglass_mapping::bridge::register_mapping_transformations()
            .expect("mapping transformations should initialize");
    });
}

fn replay_mapping_document(replacement: &str) -> String {
    format!(
        r#"{{"metadata":{{"name":"cache replay","version":"1.0"}},"source":{{"format":"csv"}},"target":{{"format":"csv"}},"mappings":[{{"source_field":"name","target_field":"display","transformation_type":"FillNull","params":{{"value":"{replacement}"}}}}]}}"#
    )
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn file_backed_mapping_reloads_changed_content_with_skip_or_external_cache() {
    register_mapping_for_replay_test();
    for external_cache in [true, false] {
        let directory = TempDir::new().expect("mapping fixture directory");
        let mapping_path = directory.path().join("mapping.json");
        std::fs::write(&mapping_path, replay_mapping_document("before")).expect("first mapping");
        let mut pipeline = make_pipeline_with_transforms();
        let mut mapping = Transformation::new("Mapping", NAME_COLUMN, "File-backed mapping");
        mapping.params = Some(HashMap::from([
            ("mapping_source".to_string(), "file".to_string()),
            (
                "mapping_path".to_string(),
                mapping_path.display().to_string(),
            ),
            ("field".to_string(), NAME_COLUMN.to_string()),
        ]));
        pipeline.pipeline[0].transformations = vec![mapping];
        let mut options = if external_cache {
            cache_options(&directory.path().join("cache"))
        } else {
            eager_options()
        };
        options.fully_lazy_execution = false;
        options.skip_unchanged = !external_cache;
        let input = df!("name" => [None::<&str>]).expect("nullable input");

        let first =
            execute_pipeline_with_options(&mut pipeline, Some(input.clone()), options.clone())
                .expect("first mapping execution");
        assert_eq!(
            first
                .output
                .column(NAME_COLUMN)
                .unwrap()
                .str()
                .unwrap()
                .get(0),
            Some("before")
        );
        std::fs::write(&mapping_path, replay_mapping_document("after")).expect("changed mapping");
        let mut replay_pipeline = if external_cache {
            let mut fresh = make_pipeline_with_transforms();
            fresh.pipeline[0].transformations = pipeline.pipeline[0].transformations.clone();
            fresh
        } else {
            pipeline
        };
        let second = execute_pipeline_with_options(&mut replay_pipeline, Some(input), options)
            .expect("changed mapping execution");
        assert_eq!(
            second
                .output
                .column(NAME_COLUMN)
                .unwrap()
                .str()
                .unwrap()
                .get(0),
            Some("after"),
            "file-backed mapping must reload content (external_cache={external_cache})"
        );
        assert_eq!(
            replay_pipeline.pipeline[0].execution_state,
            NodeExecutionState::Completed
        );
    }
}

#[test]
fn removing_validations_clears_report_after_external_cache_replay() {
    use seaglass_types::pipeline::Validation;
    use seaglass_types::validation::ValidationMode;

    let directory = TempDir::new().expect("cache fixture directory");
    let mut pipeline = make_pipeline_with_transforms();
    let mut options = cache_options(directory.path());
    options.fully_lazy_execution = false;
    let input = sample_df();

    let first = execute_pipeline_with_options(&mut pipeline, Some(input.clone()), options.clone())
        .expect("unvalidated first run");
    assert_eq!(first.receipt.nodes[0].validation_warning_count, 0);

    pipeline.pipeline[0].add_validation(
        Validation::new("age threshold", "age > 100", "age below threshold")
            .with_mode(ValidationMode::Warn),
    );
    let validated =
        execute_pipeline_with_options(&mut pipeline, Some(input.clone()), options.clone())
            .expect("validated run");
    assert_eq!(
        validated.receipt.nodes[0].validation_warning_count,
        EXPECTED_SAMPLE_HEIGHT
    );

    pipeline.pipeline[0]
        .remove_validation(0)
        .expect("validation removed through supported mutation");
    let replayed = execute_pipeline_with_options(&mut pipeline, Some(input), options)
        .expect("removed validation must not fail on cache replay");
    assert!(
        replayed.cache_hits > 0,
        "unchanged output should replay from external cache"
    );
    assert_eq!(replayed.receipt.nodes[0].validation_warning_count, 0);
    assert_eq!(
        pipeline.pipeline[0]
            .validation_report
            .as_ref()
            .expect("current validation report")
            .issue_counts()
            .warnings,
        0
    );
}

#[test]
fn public_dag_cache_replay_clears_removed_validation_report() {
    use chrono::TimeZone;
    use seaglass_pipeline::executor::execute_nodes_in_order_at;
    use seaglass_types::pipeline::Validation;
    use seaglass_types::validation::ValidationMode;

    let directory = TempDir::new().expect("cache fixture directory");
    let mut pipeline = make_pipeline_with_transforms();
    let options = cache_options(directory.path());
    let cache = options.cache.clone();
    let now = chrono::Utc
        .with_ymd_and_hms(2026, 1, 2, 3, 4, 5)
        .single()
        .expect("valid fixed timestamp");
    let mut outputs = HashMap::new();
    let mut memory_tracker = None;
    let mut execute = |pipeline: &mut Pipeline| {
        execute_nodes_in_order_at(
            pipeline,
            &mut outputs,
            &cache,
            &mut memory_tracker,
            &options,
            now,
        )
    };
    execute(&mut pipeline).expect("first DAG execution");
    pipeline.pipeline[0].add_validation(
        Validation::new("age threshold", "age > 100", "age below threshold")
            .with_mode(ValidationMode::Warn),
    );
    execute(&mut pipeline).expect("warning DAG execution");
    assert_eq!(
        pipeline.pipeline[0]
            .validation_report
            .as_ref()
            .unwrap()
            .issue_counts()
            .warnings,
        EXPECTED_SAMPLE_HEIGHT
    );
    pipeline.pipeline[0]
        .remove_validation(0)
        .expect("validation removed through supported mutation");
    execute(&mut pipeline).expect("replay after warning rule removal");
    assert_eq!(
        pipeline.pipeline[0].execution_state,
        NodeExecutionState::Cached
    );
    assert_eq!(
        pipeline.pipeline[0]
            .validation_report
            .as_ref()
            .unwrap()
            .issue_counts()
            .warnings,
        0
    );

    pipeline.pipeline[0].add_validation(
        Validation::new("age threshold", "age > 100", "age below threshold")
            .with_mode(ValidationMode::Collect),
    );
    assert!(
        matches!(
            execute(&mut pipeline),
            Err(ExecutorError::ValidationFailed(_))
        ),
        "failed validation must be observed before rule removal"
    );
    pipeline.pipeline[0]
        .remove_validation(0)
        .expect("failing rule removed through supported mutation");
    execute(&mut pipeline).expect("removed error rule must not fail on cache replay");
    assert_eq!(
        pipeline.pipeline[0].execution_state,
        NodeExecutionState::Cached
    );
    assert_eq!(
        pipeline.pipeline[0]
            .validation_report
            .as_ref()
            .unwrap()
            .issue_counts()
            .errors,
        0
    );
}

#[test]
fn inline_mapping_retains_deterministic_external_cache_hit() {
    register_mapping_for_replay_test();
    let directory = TempDir::new().expect("cache fixture directory");
    let options = cache_options(directory.path());
    let mut pipeline = make_pipeline_with_transforms();
    let mut mapping = Transformation::new("Mapping", NAME_COLUMN, "Inline mapping");
    mapping.params = Some(HashMap::from([
        ("mapping_source".to_string(), "inline".to_string()),
        (
            "mapping_content".to_string(),
            replay_mapping_document("inline"),
        ),
        ("field".to_string(), NAME_COLUMN.to_string()),
    ]));
    pipeline.pipeline[0].transformations = vec![mapping];
    let input = df!("name" => [None::<&str>]).expect("nullable input");
    let first = execute_pipeline_with_options(&mut pipeline, Some(input.clone()), options.clone())
        .expect("first inline execution");
    assert_eq!(
        first
            .output
            .column(NAME_COLUMN)
            .unwrap()
            .str()
            .unwrap()
            .get(0),
        Some("inline")
    );
    let mut replay = make_pipeline_with_transforms();
    replay.pipeline[0].transformations = pipeline.pipeline[0].transformations.clone();
    let second = execute_pipeline_with_options(&mut replay, Some(input), options)
        .expect("cached inline execution");
    assert_eq!(
        second
            .output
            .column(NAME_COLUMN)
            .unwrap()
            .str()
            .unwrap()
            .get(0),
        Some("inline")
    );
    assert_eq!(
        replay.pipeline[0].execution_state,
        NodeExecutionState::Cached
    );
    assert_eq!(second.cache_hits, 1);
}

#[test]
fn eager_skip_opt_in_reuses_unchanged_deterministic_output() {
    let mut pipeline = make_pipeline_with_transforms();
    let mut options = eager_options();
    options.skip_unchanged = true;
    let expected_names = vec!["ALICE", "BOB", "CAROL", "DAVE", "EVE"]
        .into_iter()
        .map(str::to_string)
        .collect::<Vec<_>>();

    let first = execute_pipeline_with_options(&mut pipeline, Some(sample_df()), options.clone())
        .expect("first eager run should execute");
    assert_eq!(
        names_or_return(&first.output, "first output names should exist"),
        Some(expected_names.clone())
    );
    assert_eq!(
        pipeline.pipeline[0].execution_state,
        NodeExecutionState::Completed
    );

    let reused = execute_pipeline_with_options(&mut pipeline, Some(sample_df()), options)
        .expect("unchanged eager run should reuse the node output");
    assert_eq!(
        names_or_return(&reused.output, "reused output names should exist"),
        Some(expected_names)
    );
    assert_eq!(
        pipeline.pipeline[0].execution_state,
        NodeExecutionState::Cached
    );
}

#[test]
fn eager_skip_recomputes_when_saved_output_frame_changes() {
    let mut pipeline = make_pipeline_with_transforms();
    let mut options = eager_options();
    options.skip_unchanged = true;

    execute_pipeline_with_options(&mut pipeline, Some(sample_df()), options.clone())
        .expect("first run should save transformed output");
    pipeline.pipeline[0].output_df = Some(sample_df_variant().into_shared());

    let replay = execute_pipeline_with_options(&mut pipeline, Some(sample_df()), options)
        .expect("changed saved output should trigger recomputation");
    assert_eq!(
        names_or_return(&replay.output, "recomputed output names should exist"),
        Some(
            vec!["ALICE", "BOB", "CAROL", "DAVE", "EVE"]
                .into_iter()
                .map(str::to_string)
                .collect()
        )
    );
    assert_eq!(
        pipeline.pipeline[0].execution_state,
        NodeExecutionState::Completed
    );
}

fn pipeline_dropping_unsupported_payload() -> Pipeline {
    let mut pipeline = make_pipeline_with_transforms();
    pipeline.pipeline[0].transformations.insert(
        0,
        Transformation {
            type_name: TransformationType::RemoveColumn,
            column: "payload".to_string(),
            description: "Remove unsupported payload".to_string(),
            enabled: true,
            params: Some(HashMap::from([(
                "columns".to_string(),
                r#"["payload"]"#.to_string(),
            )])),
            where_clause: None,
            validate: None,
            output_mode: OutputMode::Replace,
            index: 0,
        },
    );
    pipeline
}

fn unsupported_payload_input(first_name: &str) -> DataFrame {
    let mut frame = sample_df();
    frame
        .with_column(
            Series::new(
                NAME_COLUMN.into(),
                &[first_name, "bob", "carol", "dave", "eve"],
            )
            .into(),
        )
        .expect("input name can change");
    let payload = Series::new(
        "payload".into(),
        &["first", "second", "third", "fourth", "fifth"],
    )
    .row_encode_unordered()
    .expect("row encoding must create binary offset values")
    .into_series();
    frame
        .with_column(payload.into())
        .expect("unsupported payload must be added");
    assert!(seaglass_pipeline::node_comparison::dataframe_content_digest(&frame).is_err());
    frame
}

#[test]
fn eager_unsupported_inputs_do_not_reuse_stale_output() {
    let mut pipeline = pipeline_dropping_unsupported_payload();
    let mut options = eager_options();
    options.skip_unchanged = true;
    let first = execute_pipeline_with_options(
        &mut pipeline,
        Some(unsupported_payload_input("alice")),
        options.clone(),
    )
    .expect("dropping unsupported payload permits a typed output receipt");
    assert_eq!(
        first
            .output
            .column(NAME_COLUMN)
            .unwrap()
            .str()
            .unwrap()
            .get(0),
        Some("ALICE")
    );
    assert_eq!(
        pipeline.pipeline[0].execution_state,
        NodeExecutionState::Completed
    );
    assert_eq!(first.receipt.nodes[0].input_cache_key_u64, None);
    assert!(first.receipt.nodes[0].output_digest.is_some());

    let second = execute_pipeline_with_options(
        &mut pipeline,
        Some(unsupported_payload_input("zoe")),
        options,
    )
    .expect("changed unsupported input with supported output must execute");
    assert_eq!(
        second
            .output
            .column(NAME_COLUMN)
            .unwrap()
            .str()
            .unwrap()
            .get(0),
        Some("ZOE"),
        "second execution must not reuse stale output from different input"
    );
    assert_eq!(
        pipeline.pipeline[0].execution_state,
        NodeExecutionState::Completed
    );
    assert_eq!(second.receipt.nodes[0].input_cache_key_u64, None);
}

#[test]
fn unsupported_final_output_keeps_typed_receipt_fail_closed_without_cache_key() {
    let mut pipeline = make_pipeline_with_transforms();
    let error = execute_pipeline_with_options(
        &mut pipeline,
        Some(unsupported_payload_input("alice")),
        eager_options(),
    )
    .expect_err("unsupported final output cannot produce a typed receipt");
    assert!(error.to_string().contains("unsupported DataFrame dtype"));
    let hashes = pipeline.pipeline[0].runtime_cache_state();
    assert_eq!(hashes.last_input_hash(), None);
    assert_eq!(hashes.last_output_hash(), None);
}

#[test]
fn unhashable_eager_input_bypasses_external_cache_lookup_and_write() {
    let mut pipeline = pipeline_dropping_unsupported_payload();
    let cache = CacheCapability::enabled(InMemoryCacheAdapter::default());
    let mut options = injected_cache_options(cache.clone());
    options.fully_lazy_execution = false;
    options.skip_unchanged = true;

    for (name, expected) in [("alice", "ALICE"), ("zoe", "ZOE")] {
        let result = execute_pipeline_with_options(
            &mut pipeline,
            Some(unsupported_payload_input(name)),
            options.clone(),
        )
        .expect("unsupported input with supported output still executes");
        assert_eq!(
            result
                .output
                .column(NAME_COLUMN)
                .unwrap()
                .str()
                .unwrap()
                .get(0),
            Some(expected)
        );
        assert_eq!(
            pipeline.pipeline[0].execution_state,
            NodeExecutionState::Completed
        );
        assert_eq!(result.cache_hits, 0);
        assert_eq!(result.cache_misses, 0);
    }
    assert_eq!(cache.stats(1_700_000_000).unwrap().unwrap().entry_count, 0);
}

#[test]
fn direct_dag_unsupported_inputs_do_not_reuse_stale_output() {
    let mut pipeline = pipeline_dropping_unsupported_payload();
    let mut outputs = HashMap::new();
    let mut memory_tracker = None;
    let cache = CacheCapability::disabled();
    let mut options = eager_options();
    options.skip_unchanged = true;
    let now = chrono::DateTime::from_timestamp(1_700_000_000, 0).unwrap();

    pipeline.original_df = unsupported_payload_input("alice").into_shared();
    seaglass_pipeline::executor::execute_nodes_in_order_at(
        &mut pipeline,
        &mut outputs,
        &cache,
        &mut memory_tracker,
        &options,
        now,
    )
    .expect("first direct DAG execution succeeds");
    assert_eq!(
        pipeline.pipeline[0].execution_state,
        NodeExecutionState::Completed
    );
    assert_eq!(
        pipeline.pipeline[0].runtime_cache_state().last_input_hash(),
        None
    );

    pipeline.original_df = unsupported_payload_input("zoe").into_shared();
    seaglass_pipeline::executor::execute_nodes_in_order_at(
        &mut pipeline,
        &mut outputs,
        &cache,
        &mut memory_tracker,
        &options,
        now,
    )
    .expect("second direct DAG execution succeeds");
    assert_eq!(
        outputs[TRANSFORM_NODE_ID]
            .column(NAME_COLUMN)
            .unwrap()
            .str()
            .unwrap()
            .get(0),
        Some("ZOE"),
        "direct DAG must not reuse output from different unsupported input"
    );
    assert_eq!(
        pipeline.pipeline[0].execution_state,
        NodeExecutionState::Completed
    );
    assert_eq!(
        pipeline.pipeline[0].runtime_cache_state().last_input_hash(),
        None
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

    let mut options = eager_options();
    options.skip_unchanged = true;
    let error = execute_pipeline_with_options(&mut pipeline, Some(input), options)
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
    debug_assert_ne!(STREAMING_OUTPUT_FILE_NAME.len(), 0);
    debug_assert!(STREAMING_CHUNK_SIZE > 0_u32);
    let output_dir = Path::new("target/tmp/seaglass-pipeline-tests");
    assert!(
        std::fs::create_dir_all(output_dir).is_ok(),
        "streaming output test directory should be writable"
    );
    let output_path = output_dir.join(STREAMING_OUTPUT_FILE_NAME);
    let _ = std::fs::remove_file(&output_path);
    let mut pipeline = make_pipeline_with_transforms();
    pipeline.io.output =
        seaglass_kernel::pipeline::OutputEndpoint::File(output_path.display().to_string());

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
