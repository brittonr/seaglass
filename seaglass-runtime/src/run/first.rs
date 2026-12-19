const DEFAULT_FACT_UNAVAILABLE_REASON: &str = "not supplied";

/// Runtime-owned native cache configuration for host applications.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheConfig {
    pub cache_dir: std::path::PathBuf,
    pub max_size_mb: u64,
    pub expiration_seconds: u64,
    pub compress: bool,
}

/// Runtime-owned web cache configuration source.
#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheConfig {
    /// Read the web-shaped cache configuration from browser storage.
    BrowserStorage,
}

/// Runtime-owned streaming configuration for host applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingConfig {
    pub enabled: bool,
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::numeric_units,
            reason = "preserves public StreamingConfig.chunk_size field name for embedding callers"
        )
    )]
    pub chunk_size: u32,
    pub auto_streaming_threshold_mb: u64,
    pub show_progress: bool,
    pub max_chunk_memory_mb: u64,
}

/// Runtime-owned parallel execution configuration for host applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParallelConfig {
    pub max_threads: Option<u32>,
    pub enabled: bool,
    pub min_nodes_for_parallel: u32,
    pub work_stealing: bool,
}

/// Runtime-owned native file-loading policy for host applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileLoadPolicy {
    pub approved_roots: Vec<std::path::PathBuf>,
    pub max_whole_file_read_bytes: u64,
}

impl FileLoadPolicy {
    pub fn new(approved_roots: Vec<std::path::PathBuf>, max_whole_file_read_bytes: u64) -> Self {
        Self {
            approved_roots,
            max_whole_file_read_bytes,
        }
    }
}

/// Runtime-owned planner facts supplied by host applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionFacts {
    pub first_input_file_size_bytes: Option<u64>,
    pub first_input_file_size_source: FactSource,
    pub first_input_file_size_unavailable_reason: Option<String>,
    pub streaming_chunk_estimate: StreamingChunkEstimate,
    pub streaming_progress: StreamingProgressFacts,
    pub file_artifacts: Vec<FileArtifactFact>,
}

impl Default for ExecutionFacts {
    fn default() -> Self {
        Self {
            first_input_file_size_bytes: None,
            first_input_file_size_source: FactSource::NotSupplied,
            first_input_file_size_unavailable_reason: Some(
                DEFAULT_FACT_UNAVAILABLE_REASON.to_string(),
            ),
            streaming_chunk_estimate: StreamingChunkEstimate::Unknown {
                reason: DEFAULT_FACT_UNAVAILABLE_REASON.to_string(),
            },
            streaming_progress: StreamingProgressFacts::default(),
            file_artifacts: Vec::new(),
        }
    }
}

/// Runtime-owned source marker for host-supplied facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FactSource {
    NotSupplied,
    CallerSupplied,
    CapturedAtShell,
}

/// Runtime-owned streaming chunk estimate for host-supplied facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamingChunkEstimate {
    Known { chunks: usize },
    Unknown { reason: String },
}

/// Runtime-owned streaming progress facts for replay/audit receipts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingProgressFacts {
    pub source_byte_count: Option<u64>,
    pub row_count: Option<u64>,
    pub chunk_row_count: Option<u32>,
    pub estimate_method: StreamingProgressEstimateMethod,
    pub approximate: bool,
    pub unknown_reason: Option<String>,
}

impl Default for StreamingProgressFacts {
    fn default() -> Self {
        Self {
            source_byte_count: None,
            row_count: None,
            chunk_row_count: None,
            estimate_method: StreamingProgressEstimateMethod::NotSupplied,
            approximate: false,
            unknown_reason: Some(DEFAULT_FACT_UNAVAILABLE_REASON.to_string()),
        }
    }
}

/// Runtime-owned streaming progress estimate source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamingProgressEstimateMethod {
    NotSupplied,
    ByteMetadata,
    RowCount,
    Unknown,
}

/// Runtime-owned file artifact direction for execution facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileArtifactDirection {
    Source,
    Sink,
}

/// Runtime-owned file artifact fact for replay/audit planning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileArtifactFact {
    pub direction: FileArtifactDirection,
    pub format: String,
    pub platform: String,
    pub artifact_identity: String,
    pub support_decision: String,
    pub digest_algorithm: Option<String>,
    pub digest_hex: Option<String>,
    pub unavailable_reason: Option<String>,
}

/// Request-scoped runtime policy for optional evaluator components.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeExtensionPolicy {
    pub steel_scripted_transformations: SteelRuntimePolicy,
}

impl RuntimeExtensionPolicy {
    pub fn new() -> Self {
        Self::default()
    }

    /// Allow the built-in Steel evaluator with an explicit replay/cache policy fingerprint.
    pub fn allow_steel_scripted_transformations(policy_fingerprint: impl Into<String>) -> Self {
        Self {
            steel_scripted_transformations: SteelRuntimePolicy::AllowBuiltInEvaluator {
                policy_fingerprint: policy_fingerprint.into(),
            },
        }
    }

    /// Stable fingerprint used in execution provenance/cache identity.
    pub fn fingerprint(&self) -> String {
        super::seventh::engine_extension_policy(self.clone()).fingerprint()
    }
}

impl Default for RuntimeExtensionPolicy {
    fn default() -> Self {
        Self {
            steel_scripted_transformations: SteelRuntimePolicy::Reject,
        }
    }
}

/// Runtime-owned policy for built-in Steel Lisp scripted transformations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SteelRuntimePolicy {
    /// Reject Steel scripted transformations before executing script text.
    Reject,
    /// Permit the built-in evaluator. This is not a plugin-host grant.
    AllowBuiltInEvaluator {
        /// Caller-owned stable policy fingerprint for replay/cache identity.
        policy_fingerprint: String,
    },
}

impl SteelRuntimePolicy {
    pub fn is_allowed(&self) -> bool {
        matches!(self, Self::AllowBuiltInEvaluator { .. })
    }
}
