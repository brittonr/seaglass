pub(crate) fn engine_in_memory_request(
    request: super::fourth::InMemoryRuntimeRequest,
) -> Result<
    seaglass_pipeline::runtime::InMemoryRuntimeRequest,
    seaglass_pipeline::runtime::RuntimeError,
> {
    Ok(seaglass_pipeline::runtime::InMemoryRuntimeRequest {
        pipeline: request.pipeline,
        input: request.input,
        options: request
            .options
            .into_engine_options()
            .map_err(super::fifth::invalid_request)?,
    })
}

pub(crate) fn engine_file_request(
    request: super::fourth::FileRuntimeRequest,
) -> Result<seaglass_pipeline::runtime::FileRuntimeRequest, seaglass_pipeline::runtime::RuntimeError>
{
    Ok(seaglass_pipeline::runtime::FileRuntimeRequest {
        pipeline_path: request.pipeline_path,
        import_paths: request.import_paths,
        input_path_override: request.input_path_override,
        output_path_override: request.output_path_override,
        rejected_output_override: request.rejected_output_override,
        on_failure_override: request.on_failure_override,
        options: request
            .options
            .into_engine_options()
            .map_err(super::fifth::invalid_request)?,
        file_policy: engine_runtime_file_policy(request.file_policy),
    })
}

pub(crate) fn engine_prepared_file_request(
    request: super::fourth::PreparedFileRuntimeRequest,
) -> Result<
    seaglass_pipeline::runtime::PreparedFileRuntimeRequest,
    seaglass_pipeline::runtime::RuntimeError,
> {
    // RT-7: the prepared facade retained the effective cache configuration;
    // restore it before engine option composition so an enabled cache is
    // never re-validated without a configuration.
    let mut options = request.options;
    options.cache_config = request.cache_config;
    Ok(seaglass_pipeline::runtime::PreparedFileRuntimeRequest {
        pipeline: request.pipeline,
        options: options
            .into_engine_options()
            .map_err(super::fifth::invalid_request)?,
    })
}

pub(crate) fn runtime_prepared_file_request(
    request: seaglass_pipeline::runtime::PreparedFileRuntimeRequest,
) -> super::fourth::PreparedFileRuntimeRequest {
    super::fourth::PreparedFileRuntimeRequest {
        pipeline: request.pipeline,
        options: super::second::ExecutionOptions::from(request.options),
        // RT-7: prepare_file_runtime_request restores the effective value.
        cache_config: None,
    }
}

fn engine_runtime_file_policy(
    policy: super::fourth::RuntimeFilePolicy,
) -> seaglass_pipeline::runtime::RuntimeFilePolicy {
    seaglass_pipeline::runtime::RuntimeFilePolicy {
        require_input_file: policy.require_input_file,
        require_output_file: policy.require_output_file,
        verify_input_paths: policy.verify_input_paths,
        allow_output_overwrite: policy.allow_output_overwrite,
        input_load_policy: policy.input_load_policy.map(engine_file_load_policy),
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn engine_cache_config(
    config: &super::first::CacheConfig,
) -> seaglass_pipeline::cache::CacheConfig {
    seaglass_pipeline::cache::CacheConfig {
        cache_dir: config.cache_dir.clone(),
        max_size_mb: config.max_size_mb,
        expiration_seconds: config.expiration_seconds,
        compress: config.compress,
    }
}

pub(crate) const fn engine_streaming_config(
    config: super::first::StreamingConfig,
) -> seaglass_pipeline::streaming::StreamingConfig {
    seaglass_pipeline::streaming::StreamingConfig {
        enabled: config.enabled,
        chunk_size: config.chunk_size,
        auto_streaming_threshold_mb: config.auto_streaming_threshold_mb,
        show_progress: config.show_progress,
        max_chunk_memory_mb: config.max_chunk_memory_mb,
    }
}

pub(crate) const fn runtime_streaming_config(
    config: seaglass_pipeline::streaming::StreamingConfig,
) -> super::first::StreamingConfig {
    super::first::StreamingConfig {
        enabled: config.enabled,
        chunk_size: config.chunk_size,
        auto_streaming_threshold_mb: config.auto_streaming_threshold_mb,
        show_progress: config.show_progress,
        max_chunk_memory_mb: config.max_chunk_memory_mb,
    }
}

pub(crate) const fn engine_parallel_config(
    config: super::first::ParallelConfig,
) -> seaglass_pipeline::parallel::ParallelConfig {
    seaglass_pipeline::parallel::ParallelConfig {
        max_threads: config.max_threads,
        enabled: config.enabled,
        min_nodes_for_parallel: config.min_nodes_for_parallel,
        work_stealing: config.work_stealing,
    }
}

pub(crate) const fn runtime_parallel_config(
    config: seaglass_pipeline::parallel::ParallelConfig,
) -> super::first::ParallelConfig {
    super::first::ParallelConfig {
        max_threads: config.max_threads,
        enabled: config.enabled,
        min_nodes_for_parallel: config.min_nodes_for_parallel,
        work_stealing: config.work_stealing,
    }
}

pub(crate) fn engine_file_load_policy(
    policy: super::first::FileLoadPolicy,
) -> seaglass_pipeline::executor::data_loading::FileLoadPolicy {
    seaglass_pipeline::executor::data_loading::FileLoadPolicy {
        approved_roots: policy.approved_roots,
        max_whole_file_read_bytes: policy.max_whole_file_read_bytes,
    }
}

pub(crate) fn runtime_file_load_policy(
    policy: seaglass_pipeline::executor::data_loading::FileLoadPolicy,
) -> super::first::FileLoadPolicy {
    super::first::FileLoadPolicy {
        approved_roots: policy.approved_roots,
        max_whole_file_read_bytes: policy.max_whole_file_read_bytes,
    }
}

pub(crate) fn engine_execution_facts(
    facts: super::first::ExecutionFacts,
) -> seaglass_pipeline::executor::ExecutionFacts {
    seaglass_pipeline::executor::ExecutionFacts {
        first_input_file_size_bytes: facts.first_input_file_size_bytes,
        first_input_file_size_source: super::seventh::engine_fact_source(
            facts.first_input_file_size_source,
        ),
        first_input_file_size_unavailable_reason: facts.first_input_file_size_unavailable_reason,
        streaming_chunk_estimate: super::seventh::engine_streaming_chunk_estimate(
            facts.streaming_chunk_estimate,
        ),
        streaming_progress: super::seventh::engine_streaming_progress_facts(
            facts.streaming_progress,
        ),
        file_artifacts: facts
            .file_artifacts
            .into_iter()
            .map(super::seventh::engine_file_artifact_fact)
            .collect(),
    }
}

pub(crate) fn runtime_execution_facts(
    facts: seaglass_pipeline::executor::ExecutionFacts,
) -> super::first::ExecutionFacts {
    super::first::ExecutionFacts {
        first_input_file_size_bytes: facts.first_input_file_size_bytes,
        first_input_file_size_source: super::seventh::runtime_fact_source(
            facts.first_input_file_size_source,
        ),
        first_input_file_size_unavailable_reason: facts.first_input_file_size_unavailable_reason,
        streaming_chunk_estimate: super::seventh::runtime_streaming_chunk_estimate(
            facts.streaming_chunk_estimate,
        ),
        streaming_progress: super::seventh::runtime_streaming_progress_facts(
            facts.streaming_progress,
        ),
        file_artifacts: facts
            .file_artifacts
            .into_iter()
            .map(super::seventh::runtime_file_artifact_fact)
            .collect(),
    }
}
