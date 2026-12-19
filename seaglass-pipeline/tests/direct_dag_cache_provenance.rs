//! Public direct-DAG cache replay must prove the stored output and execution context.

use chrono::{DateTime, Utc};
use polars::prelude::*;
use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
use seaglass_pipeline::artifact_provenance::TypedArtifactProvenance;
use seaglass_pipeline::backend::polars::data_frame_to_runtime_table;
use seaglass_pipeline::cache::provider::{
    CacheCapability, CacheLookupOutcome, CacheLookupRequest, CachePort, CachePortError,
    CachePortMissReason, CachePortStats, CacheWriteOutcome, CacheWriteRequest,
};
use seaglass_pipeline::executor::{execute_nodes_in_order_at, ExecutionOptions};
use seaglass_pipeline::node_comparison::try_hash_dataframe;
use seaglass_types::pipeline::{Node, NodeExecutionState, Pipeline};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Default)]
struct StoredArtifact {
    entry: Option<CacheWriteRequest>,
    writes: usize,
    corrupt: bool,
    unavailable: bool,
}

struct TestCache(Arc<Mutex<StoredArtifact>>);

fn locked_state(
    state: &Arc<Mutex<StoredArtifact>>,
) -> Result<MutexGuard<'_, StoredArtifact>, CachePortError> {
    state.lock().map_err(|_| CachePortError::AdapterFailure {
        reason: "cache state lock poisoned".to_string(),
    })
}

impl CachePort for TestCache {
    fn lookup(
        &mut self,
        request: &CacheLookupRequest,
    ) -> Result<CacheLookupOutcome, CachePortError> {
        let state = locked_state(&self.0)?;
        if state.corrupt {
            return Ok(CacheLookupOutcome::Corrupt {
                reason: "invalid cache artifact".to_string(),
            });
        }
        if state.unavailable {
            return Ok(CacheLookupOutcome::Unavailable {
                reason: "cache storage unavailable".to_string(),
            });
        }
        match state.entry.as_ref().filter(|entry| {
            entry.node_id == request.node_id
                && entry.input_hash == request.input_hash
                && entry.config_hash == request.config_hash
        }) {
            Some(entry) => Ok(CacheLookupOutcome::Hit(Box::new(entry.artifact.clone()))),
            None => Ok(CacheLookupOutcome::Miss {
                reason: CachePortMissReason::NotFound,
            }),
        }
    }

    fn write(&mut self, request: CacheWriteRequest) -> Result<CacheWriteOutcome, CachePortError> {
        let mut state = locked_state(&self.0)?;
        state.entry = Some(request);
        state.writes += 1;
        Ok(CacheWriteOutcome::Stored)
    }

    fn stats(&self, _now_secs: u64) -> Result<Option<CachePortStats>, CachePortError> {
        Ok(None)
    }

    fn clear(&mut self) -> Result<(), CachePortError> {
        locked_state(&self.0)?.entry = None;
        Ok(())
    }
}

fn fixture() -> (Pipeline, CacheCapability, Arc<Mutex<StoredArtifact>>) {
    let mut pipeline = Pipeline::new();
    pipeline.original_df = df!("value" => [1_i64]).expect("input frame").into_shared();
    pipeline
        .pipeline
        .push(Node::new("source".try_into().expect("node ID"), "Source"));
    let state = Arc::new(Mutex::new(StoredArtifact::default()));
    let cache = CacheCapability::enabled(TestCache(Arc::clone(&state)));
    (pipeline, cache, state)
}

fn run(pipeline: &mut Pipeline, cache: &CacheCapability) -> (i64, NodeExecutionState) {
    let now = DateTime::<Utc>::from_timestamp(1_700_000_000, 0).expect("timestamp");
    let mut outputs = HashMap::new();
    let options = ExecutionOptions {
        skip_unchanged: false,
        ..Default::default()
    };
    execute_nodes_in_order_at(pipeline, &mut outputs, cache, &mut None, &options, now)
        .expect("public direct DAG execution");
    let output = outputs["source"].column("value").expect("output column");
    let value = output
        .i64()
        .expect("integer output")
        .get(0)
        .expect("output row");
    (value, pipeline.pipeline[0].execution_state.clone())
}

#[test]
fn missing_provenance_recomputes_instead_of_replaying_foreign_output() {
    let (mut pipeline, cache, state) = fixture();
    assert_eq!(run(&mut pipeline, &cache).0, 1);
    {
        let mut state = locked_state(&state).expect("cache state lock");
        let entry = state.entry.as_mut().expect("first cache write");
        entry.artifact.provenance = None;
        entry.artifact.table =
            data_frame_to_runtime_table(&df!("value" => [999_i64]).unwrap()).unwrap();
    }
    assert_eq!(
        run(&mut pipeline, &cache),
        (1, NodeExecutionState::Completed)
    );
    let state = locked_state(&state).expect("cache state lock");
    assert_eq!(state.writes, 2);
    assert!(state.entry.as_ref().unwrap().artifact.provenance.is_some());
}

#[test]
fn changed_payload_recomputes_and_preserves_original_output_digest() {
    let (mut pipeline, cache, state) = fixture();
    assert_eq!(run(&mut pipeline, &cache).0, 1);
    let original_hash =
        try_hash_dataframe(pipeline.pipeline[0].output_df.as_ref().unwrap()).unwrap();
    {
        let mut state = locked_state(&state).expect("cache state lock");
        let entry = state.entry.as_mut().expect("first cache write");
        assert!(
            entry.artifact.provenance.is_some(),
            "direct writer must persist typed proof"
        );
        assert_eq!(entry.output_hash, original_hash);
        entry.artifact.table =
            data_frame_to_runtime_table(&df!("value" => [999_i64]).unwrap()).unwrap();
    }
    assert_eq!(
        run(&mut pipeline, &cache),
        (1, NodeExecutionState::Completed)
    );
    assert_eq!(
        pipeline.pipeline[0]
            .runtime_cache_state()
            .last_output_hash(),
        Some(original_hash)
    );
    assert_eq!(locked_state(&state).expect("cache state lock").writes, 2);
}

#[test]
fn unchanged_artifact_replays_without_rewriting_it() {
    let (mut pipeline, cache, state) = fixture();
    assert_eq!(
        run(&mut pipeline, &cache),
        (1, NodeExecutionState::Completed)
    );
    let original = locked_state(&state)
        .expect("cache state lock")
        .entry
        .as_ref()
        .unwrap()
        .artifact
        .clone();
    assert_eq!(run(&mut pipeline, &cache), (1, NodeExecutionState::Cached));
    let state = locked_state(&state).expect("cache state lock");
    assert_eq!(state.writes, 1, "a valid hit must not rewrite the artifact");
    assert_eq!(state.entry.as_ref().unwrap().artifact, original);
}

#[test]
fn foreign_pipeline_provenance_recomputes_even_with_matching_lookup_key() {
    let (mut pipeline, cache, state) = fixture();
    assert_eq!(run(&mut pipeline, &cache).0, 1);
    let original_provenance = locked_state(&state)
        .expect("cache state lock")
        .entry
        .as_ref()
        .unwrap()
        .artifact
        .provenance
        .clone()
        .unwrap();
    pipeline
        .pipeline
        .push(Node::new("other".try_into().unwrap(), "Other"));
    let now = DateTime::<Utc>::from_timestamp(1_700_000_000, 0).unwrap();
    let mut outputs = HashMap::new();
    let options = ExecutionOptions {
        skip_unchanged: false,
        ..Default::default()
    };
    execute_nodes_in_order_at(
        &mut pipeline,
        &mut outputs,
        &cache,
        &mut None,
        &options,
        now,
    )
    .expect("second DAG run");
    assert_eq!(
        pipeline.pipeline[0].execution_state,
        NodeExecutionState::Completed
    );
    assert_eq!(
        outputs["source"]
            .column("value")
            .unwrap()
            .i64()
            .unwrap()
            .get(0),
        Some(1)
    );
    assert_ne!(
        locked_state(&state)
            .expect("cache state lock")
            .entry
            .as_ref()
            .unwrap()
            .artifact
            .provenance
            .as_ref(),
        Some(&original_provenance)
    );
}

#[test]
fn foreign_node_options_or_input_provenance_recomputes() {
    let alterations: [fn(&mut TypedArtifactProvenance); 3] = [
        |proof| proof.node_fingerprint.as_mut().unwrap().hex = "00".repeat(32),
        |proof| proof.execution_options_fingerprint.hex = "00".repeat(32),
        |proof| proof.input_fingerprint.value ^= 1,
    ];
    for change in alterations {
        let (mut pipeline, cache, state) = fixture();
        assert_eq!(run(&mut pipeline, &cache).0, 1);
        {
            let mut state = locked_state(&state).expect("cache state lock");
            let artifact = &mut state.entry.as_mut().unwrap().artifact;
            change(artifact.provenance.as_mut().expect("cache proof"));
        }
        assert_eq!(
            run(&mut pipeline, &cache),
            (1, NodeExecutionState::Completed)
        );
        assert_eq!(locked_state(&state).expect("cache state lock").writes, 2);
    }
}

#[test]
fn corrupt_artifact_recomputes_instead_of_failing_the_pipeline() {
    let (mut pipeline, cache, state) = fixture();
    assert_eq!(run(&mut pipeline, &cache).0, 1);
    locked_state(&state).expect("cache state lock").corrupt = true;
    assert_eq!(
        run(&mut pipeline, &cache),
        (1, NodeExecutionState::Completed)
    );
    assert_eq!(locked_state(&state).expect("cache state lock").writes, 2);
}

#[test]
fn unavailable_storage_remains_an_operational_error() {
    let (mut pipeline, cache, state) = fixture();
    assert_eq!(run(&mut pipeline, &cache).0, 1);
    locked_state(&state).expect("cache state lock").unavailable = true;
    let now = DateTime::<Utc>::from_timestamp(1_700_000_000, 0).expect("timestamp");
    let mut outputs = HashMap::new();
    let options = ExecutionOptions {
        skip_unchanged: false,
        ..Default::default()
    };
    let error = execute_nodes_in_order_at(
        &mut pipeline,
        &mut outputs,
        &cache,
        &mut None,
        &options,
        now,
    )
    .expect_err("storage unavailability must not be treated as invalid content");
    assert!(
        matches!(error, seaglass_pipeline::executor::ExecutorError::CacheError(reason) if reason == "cache storage unavailable")
    );
    assert_eq!(locked_state(&state).expect("cache state lock").writes, 1);
    assert_eq!(outputs.len(), 0);
}
