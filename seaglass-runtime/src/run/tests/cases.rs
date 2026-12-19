#[test]
fn max_output_rows_propagates_to_engine_options() {
    let options = super::super::second::ExecutionOptions {
        max_output_rows: Some(super::MAX_OUTPUT_ROWS_FIXTURE),
        ..super::super::second::ExecutionOptions::default()
    };
    let engine = options
        .into_engine_options()
        .expect("default runtime options should convert");
    assert_eq!(engine.max_output_rows, Some(super::MAX_OUTPUT_ROWS_FIXTURE));
    assert_eq!(engine.max_output_estimated_bytes, None);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn runtime_options_convert_valid_configuration_to_executor_options() {
    let options = valid_runtime_options();

    let engine = options
        .clone()
        .into_engine_options()
        .expect("valid options should convert");

    assert!(engine.cache.is_enabled());
    assert_eq!(engine.enable_cache, options.enable_cache);
    assert_eq!(
        engine.streaming_config.is_some(),
        options.streaming_config.is_some()
    );
    assert_eq!(
        engine.parallel_config.is_some(),
        options.parallel_config.is_some()
    );
    assert_eq!(
        engine.execution_facts.is_some(),
        options.execution_facts.is_some()
    );
}

#[test]
fn runtime_extension_policy_fingerprint_matches_executor_adapter() {
    let policy = super::super::first::RuntimeExtensionPolicy::allow_steel_scripted_transformations(
        super::POLICY_FINGERPRINT,
    );
    let engine_policy = super::super::seventh::engine_extension_policy(policy.clone());

    assert_eq!(policy.fingerprint(), engine_policy.fingerprint());
}

#[test]
fn runtime_options_reject_empty_steel_policy_fingerprint() {
    let mut options = super::super::second::ExecutionOptions::new();
    options.extension_policy =
        super::super::first::RuntimeExtensionPolicy::allow_steel_scripted_transformations(" ");

    let error = options
        .into_engine_options()
        .expect_err("empty Steel policy fingerprint should fail closed");

    assert_eq!(
        error,
        super::super::fifth::RuntimeOptionsError::EmptySteelPolicyFingerprint
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn runtime_options_reject_enabled_cache_without_configuration() {
    let mut options = super::super::second::ExecutionOptions::new();
    options.enable_cache = true;

    let error = options
        .into_engine_options()
        .expect_err("enabled cache without configuration should fail closed");

    assert_eq!(
        error,
        super::super::fifth::RuntimeOptionsError::EnabledCacheMissingConfiguration
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn runtime_options_reject_zero_cache_size() {
    let mut options = super::super::second::ExecutionOptions::new();
    options.enable_cache = true;
    options.cache_config = Some(super::super::first::CacheConfig {
        cache_dir: std::path::PathBuf::from(super::CACHE_DIR),
        max_size_mb: 0,
        expiration_seconds: super::CACHE_EXPIRATION_SECONDS,
        compress: true,
    });

    let error = options
        .into_engine_options()
        .expect_err("zero cache size should fail closed");

    assert_eq!(
        error,
        super::super::fifth::RuntimeOptionsError::ZeroCacheSize
    );
}

#[test]
fn runtime_options_reject_zero_streaming_chunk_size() {
    let mut options = super::super::second::ExecutionOptions::new();
    options.streaming_config = Some(super::super::first::StreamingConfig {
        enabled: true,
        chunk_size: 0,
        auto_streaming_threshold_mb: super::STREAMING_THRESHOLD_MB,
        show_progress: false,
        max_chunk_memory_mb: super::STREAMING_CHUNK_MEMORY_MB,
    });

    let error = options
        .into_engine_options()
        .expect_err("zero streaming chunk size should fail closed");

    assert_eq!(
        error,
        super::super::fifth::RuntimeOptionsError::ZeroStreamingChunkSize
    );
}

#[test]
fn runtime_options_reject_zero_memory_budget() {
    let mut options = super::super::second::ExecutionOptions::new();
    options.enable_memory_budget = true;
    options.memory_budget_mb = Some(0);

    let error = options
        .into_engine_options()
        .expect_err("zero memory budget should fail closed");

    assert_eq!(
        error,
        super::super::fifth::RuntimeOptionsError::ZeroMemoryBudget
    );
}

#[cfg(not(target_arch = "wasm32"))]
fn valid_runtime_options() -> super::super::second::ExecutionOptions {
    debug_assert!(super::CACHE_SIZE_MB > 0);
    debug_assert!(super::STREAMING_CHUNK_SIZE > 0);
    let memory_budget =
        usize::try_from(super::CACHE_SIZE_MB).expect("cache size MB should fit in usize");
    super::super::second::ExecutionOptions {
        skip_unchanged: true,
        verbose: true,
        enable_cache: true,
        cache_config: Some(super::super::first::CacheConfig {
            cache_dir: std::path::PathBuf::from(super::CACHE_DIR),
            max_size_mb: super::CACHE_SIZE_MB,
            expiration_seconds: super::CACHE_EXPIRATION_SECONDS,
            compress: true,
        }),
        enable_streaming: true,
        streaming_config: Some(super::super::first::StreamingConfig {
            enabled: true,
            chunk_size: super::STREAMING_CHUNK_SIZE,
            auto_streaming_threshold_mb: super::STREAMING_THRESHOLD_MB,
            show_progress: true,
            max_chunk_memory_mb: super::STREAMING_CHUNK_MEMORY_MB,
        }),
        track_memory: true,
        enable_type_inference: true,
        dry_run: true,
        enable_memory_budget: true,
        memory_budget_mb: Some(memory_budget),
        max_output_rows: Some(super::MAX_OUTPUT_ROWS_FIXTURE),
        enable_parallel: true,
        parallel_config: Some(super::super::first::ParallelConfig {
            max_threads: Some(super::PARALLEL_THREADS),
            enabled: true,
            min_nodes_for_parallel: super::PARALLEL_NODE_THRESHOLD,
            work_stealing: true,
        }),
        fully_lazy_execution: false,
        allow_output_overwrite: false,
        input_load_policy: Some(super::super::first::FileLoadPolicy::new(
            vec![std::path::PathBuf::from(".")],
            super::FILE_READ_LIMIT_BYTES,
        )),
        execution_timestamp: None,
        execution_facts: Some(super::super::first::ExecutionFacts::default()),
        require_explicit_execution_timestamp: false,
        extension_policy:
            super::super::first::RuntimeExtensionPolicy::allow_steel_scripted_transformations(
                super::POLICY_FINGERPRINT,
            ),
        provider_host: None,
    }
}
