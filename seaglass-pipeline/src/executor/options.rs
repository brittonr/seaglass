use std::borrow::Cow;

use chrono::{DateTime, Utc};

use crate::cache::port::CacheCapability;
use crate::streaming::StreamingConfig;

use super::{data_loading, planner, ExecutorError};

/// Request-scoped extension policy for optional evaluator components.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeExtensionPolicy {
    /// Policy for built-in Steel Lisp scripted transformations.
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
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"seaglass-runtime-extension-policy:v1");
        match &self.steel_scripted_transformations {
            SteelRuntimePolicy::Reject => hasher.update(b"steel:reject"),
            SteelRuntimePolicy::AllowBuiltInEvaluator { policy_fingerprint } => {
                hasher.update(b"steel:allow-built-in-evaluator");
                hasher.update(policy_fingerprint.as_bytes())
            }
        };
        hasher.finalize().to_hex().to_string()
    }
}

impl Default for RuntimeExtensionPolicy {
    fn default() -> Self {
        Self {
            steel_scripted_transformations: SteelRuntimePolicy::Reject,
        }
    }
}

/// Request-scoped runtime policy for Steel Lisp scripted transformations.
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

/// Pipeline execution options.
#[derive(Debug, Clone)]
pub struct ExecutionOptions {
    /// Skip nodes where input data hasn't changed
    pub skip_unchanged: bool,
    /// Enable verbose logging
    pub verbose: bool,
    /// Enable the injected cache capability.
    pub enable_cache: bool,
    /// Completed cache capability selected by the composition shell.
    pub cache: CacheCapability,
    /// Enable streaming mode for large files
    pub enable_streaming: bool,
    /// Streaming configuration
    pub streaming_config: Option<crate::streaming::StreamingConfig>,
    /// Enable memory tracking
    pub track_memory: bool,
    /// Enable automatic type inference and conversion
    pub enable_type_inference: bool,
    /// Dry run mode - preview transformations without saving output
    pub dry_run: bool,
    /// Enable memory budget management for result sharing
    pub enable_memory_budget: bool,
    /// Memory budget in MB (None = use default)
    pub memory_budget_mb: Option<usize>,
    /// Override for the maximum output rows the execution sink and the native and
    /// streaming file writers will admit. Defaults to the closed sink bound when
    /// unset.
    pub max_output_rows: Option<usize>,
    /// Override for the maximum estimated output bytes the execution sink and the
    /// native and streaming file writers will admit. Defaults to the closed sink
    /// bound when unset.
    pub max_output_estimated_bytes: Option<usize>,
    /// Enable parallel node execution
    pub enable_parallel: bool,
    /// Parallel execution configuration
    pub parallel_config: Option<crate::parallel::ParallelConfig>,
    /// Enable fully lazy execution (only collect at the end of pipeline)
    /// This provides 10-100x performance improvement but requires all nodes
    /// to be processed in sequence without intermediate results
    pub fully_lazy_execution: bool,
    /// Permit atomic replacement of an existing native output file (RT-5).
    pub allow_output_overwrite: bool,
    /// Native file-loading policy for path approval and whole-file read limits.
    pub input_load_policy: Option<data_loading::FileLoadPolicy>,
    /// Semantic execution timestamp supplied by the shell boundary.
    pub execution_timestamp: Option<DateTime<Utc>>,
    /// Replay/planner facts supplied by the caller or captured by shell helpers.
    pub execution_facts: Option<planner::ExecutionFacts>,
    /// Require callers to provide `execution_timestamp` instead of using the
    /// shell wall-clock fallback. Use for replay/audit-sensitive library calls.
    pub require_explicit_execution_timestamp: bool,
    /// Request-scoped extension policy for optional evaluator components.
    pub extension_policy: RuntimeExtensionPolicy,
    /// Host-authorized registry, policy and dispatcher for provider endpoints.
    pub provider_host: Option<seaglass_registry_model::ProviderHostCapability>,
}

impl ExecutionOptions {
    pub fn new() -> Self {
        Self {
            skip_unchanged: false,
            verbose: false,
            enable_cache: false,
            cache: CacheCapability::disabled(),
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
            extension_policy: RuntimeExtensionPolicy::default(),
            provider_host: None,
        }
    }

    /// Streaming configuration in effect: the caller-supplied config, or
    /// [`StreamingConfig::default`] (including its auto-streaming size threshold)
    /// when none was supplied.
    pub fn effective_streaming_config(&self) -> Cow<'_, StreamingConfig> {
        self.streaming_config
            .as_ref()
            .map_or_else(|| Cow::Owned(StreamingConfig::default()), Cow::Borrowed)
    }
}

impl Default for ExecutionOptions {
    fn default() -> Self {
        Self {
            skip_unchanged: false,
            verbose: false,
            enable_cache: false,
            cache: CacheCapability::disabled(),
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
            extension_policy: RuntimeExtensionPolicy::default(),
            provider_host: None,
        }
    }
}

/// Functional core: return options with an explicit execution timestamp attached.
pub(crate) fn options_with_execution_timestamp(
    mut options: ExecutionOptions,
    execution_timestamp: DateTime<Utc>,
) -> ExecutionOptions {
    options.execution_timestamp = Some(execution_timestamp);
    options
}

/// Functional core: enforce replay-sensitive timestamp policy over explicit options.
pub(crate) fn require_execution_timestamp_for_replay(
    options: &ExecutionOptions,
) -> Result<(), ExecutorError> {
    if options.require_explicit_execution_timestamp && options.execution_timestamp.is_none() {
        return Err(missing_replay_timestamp_error());
    }

    Ok(())
}

pub(crate) fn missing_replay_timestamp_error() -> ExecutorError {
    ExecutorError::Configuration(
        "execution_timestamp is required for replay/audit execution".to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLICY_FINGERPRINT: &str = "policy-fingerprint";

    #[test]
    fn replay_timestamp_requirement_accepts_explicit_timestamp() -> Result<(), String> {
        let mut options = ExecutionOptions::default();
        options.require_explicit_execution_timestamp = true;
        let timestamp = DateTime::parse_from_rfc3339("2026-07-04T00:00:00Z")
            .map_err(|error| error.to_string())?
            .with_timezone(&Utc);
        let options = options_with_execution_timestamp(options, timestamp);

        require_execution_timestamp_for_replay(&options).map_err(|error| error.to_string())
    }

    #[test]
    fn replay_timestamp_requirement_rejects_missing_timestamp() {
        let mut options = ExecutionOptions::default();
        options.require_explicit_execution_timestamp = true;

        let error = require_execution_timestamp_for_replay(&options)
            .expect_err("missing timestamp should fail");

        assert_eq!(error, missing_replay_timestamp_error());
    }

    #[test]
    fn steel_policy_fingerprint_changes_when_policy_is_enabled() {
        let reject = RuntimeExtensionPolicy::default().fingerprint();
        let allow =
            RuntimeExtensionPolicy::allow_steel_scripted_transformations(POLICY_FINGERPRINT)
                .fingerprint();

        assert_ne!(reject, allow);
    }
}
