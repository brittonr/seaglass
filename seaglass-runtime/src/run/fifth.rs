#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RuntimeOptionsError {
    EmptySteelPolicyFingerprint,
    #[cfg(not(target_arch = "wasm32"))]
    EmptyCacheDirectory,
    #[cfg(not(target_arch = "wasm32"))]
    ZeroCacheSize,
    EnabledCacheMissingConfiguration,
    CacheInitializationFailed {
        reason: String,
    },
    ZeroStreamingChunkSize,
    ZeroParallelThreadCount,
    ZeroParallelNodeThreshold,
    ZeroWholeFileReadLimit,
    ZeroMemoryBudget,
}

impl std::fmt::Display for RuntimeOptionsError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptySteelPolicyFingerprint => formatter
                .write_str("Steel scripted transformation policy fingerprint must not be empty"),
            #[cfg(not(target_arch = "wasm32"))]
            Self::EmptyCacheDirectory => {
                formatter.write_str("runtime cache directory must not be empty")
            }
            #[cfg(not(target_arch = "wasm32"))]
            Self::ZeroCacheSize => {
                formatter.write_str("runtime cache max_size_mb must be greater than zero")
            }
            Self::EnabledCacheMissingConfiguration => formatter
                .write_str("runtime cache is enabled but no cache configuration was supplied"),
            Self::CacheInitializationFailed { reason } => {
                write!(formatter, "runtime cache initialization failed: {reason}")
            }
            Self::ZeroStreamingChunkSize => {
                formatter.write_str("runtime streaming chunk_size must be greater than zero")
            }
            Self::ZeroParallelThreadCount => formatter
                .write_str("runtime parallel max_threads must be greater than zero when supplied"),
            Self::ZeroParallelNodeThreshold => formatter
                .write_str("runtime parallel min_nodes_for_parallel must be greater than zero"),
            Self::ZeroWholeFileReadLimit => formatter
                .write_str("runtime file load max_whole_file_read_bytes must be greater than zero"),
            Self::ZeroMemoryBudget => {
                formatter.write_str("runtime memory budget must be greater than zero")
            }
        }
    }
}

impl std::error::Error for RuntimeOptionsError {}

pub(crate) fn validate_execution_options(
    options: &super::second::ExecutionOptions,
) -> Result<(), RuntimeOptionsError> {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(config) = options.cache_config.as_ref() {
        validate_cache_config(config)?;
    }
    if let Some(config) = options.streaming_config.as_ref() {
        validate_streaming_config(config)?;
    }
    if let Some(config) = options.parallel_config.as_ref() {
        validate_parallel_config(config)?;
    }
    if let Some(policy) = options.input_load_policy.as_ref() {
        validate_file_load_policy(policy)?;
    }
    if options.enable_memory_budget && options.memory_budget_mb == Some(0) {
        return Err(RuntimeOptionsError::ZeroMemoryBudget);
    }
    validate_extension_policy(&options.extension_policy)
}

pub(crate) fn compose_cache(
    enable_cache: bool,
    config: Option<&super::first::CacheConfig>,
) -> Result<seaglass_pipeline::cache::port::CacheCapability, RuntimeOptionsError> {
    if !enable_cache {
        return Ok(seaglass_pipeline::cache::port::CacheCapability::disabled());
    }
    compose_platform_cache(config)
}

#[cfg(not(target_arch = "wasm32"))]
fn compose_platform_cache(
    config: Option<&super::first::CacheConfig>,
) -> Result<seaglass_pipeline::cache::port::CacheCapability, RuntimeOptionsError> {
    let config = config.ok_or(RuntimeOptionsError::EnabledCacheMissingConfiguration)?;
    validate_cache_config(config)?;
    let adapter = seaglass_pipeline::cache::NativeCacheAdapter::new(
        super::sixth::engine_cache_config(config),
    )
    .map_err(|error| RuntimeOptionsError::CacheInitializationFailed {
        reason: error.to_string(),
    })?;
    Ok(seaglass_pipeline::cache::port::CacheCapability::enabled(
        adapter,
    ))
}

#[cfg(target_arch = "wasm32")]
fn compose_platform_cache(
    config: Option<&super::first::CacheConfig>,
) -> Result<seaglass_pipeline::cache::port::CacheCapability, RuntimeOptionsError> {
    let config = config.ok_or(RuntimeOptionsError::EnabledCacheMissingConfiguration)?;
    let super::first::CacheConfig::BrowserStorage = config;
    crate::web_cache::compose_web_cache_from_storage().map_err(|error| {
        RuntimeOptionsError::CacheInitializationFailed {
            reason: error.to_string(),
        }
    })
}

#[cfg(not(target_arch = "wasm32"))]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "PathBuf::as_os_str and OsStr::is_empty are not const fn on the workspace toolchain"
    )
)]
fn validate_cache_config(config: &super::first::CacheConfig) -> Result<(), RuntimeOptionsError> {
    if config.cache_dir.as_os_str().is_empty() {
        return Err(RuntimeOptionsError::EmptyCacheDirectory);
    }
    if config.max_size_mb == 0 {
        return Err(RuntimeOptionsError::ZeroCacheSize);
    }
    Ok(())
}

const fn validate_streaming_config(
    config: &super::first::StreamingConfig,
) -> Result<(), RuntimeOptionsError> {
    if config.chunk_size == 0 {
        return Err(RuntimeOptionsError::ZeroStreamingChunkSize);
    }
    Ok(())
}

const fn validate_parallel_config(
    config: &super::first::ParallelConfig,
) -> Result<(), RuntimeOptionsError> {
    if matches!(config.max_threads, Some(0)) {
        return Err(RuntimeOptionsError::ZeroParallelThreadCount);
    }
    if config.min_nodes_for_parallel == 0 {
        return Err(RuntimeOptionsError::ZeroParallelNodeThreshold);
    }
    Ok(())
}

const fn validate_file_load_policy(
    policy: &super::first::FileLoadPolicy,
) -> Result<(), RuntimeOptionsError> {
    if policy.max_whole_file_read_bytes == 0 {
        return Err(RuntimeOptionsError::ZeroWholeFileReadLimit);
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "str::trim is not const fn on the workspace toolchain"
    )
)]
fn validate_extension_policy(
    policy: &super::first::RuntimeExtensionPolicy,
) -> Result<(), RuntimeOptionsError> {
    match &policy.steel_scripted_transformations {
        super::first::SteelRuntimePolicy::Reject => Ok(()),
        super::first::SteelRuntimePolicy::AllowBuiltInEvaluator { policy_fingerprint } => {
            if policy_fingerprint.trim().is_empty() {
                return Err(RuntimeOptionsError::EmptySteelPolicyFingerprint);
            }
            Ok(())
        }
    }
}

pub(crate) fn invalid_request(
    error: RuntimeOptionsError,
) -> seaglass_pipeline::runtime::RuntimeError {
    seaglass_pipeline::runtime::RuntimeError::InvalidRequest {
        reason: error.to_string(),
    }
}
