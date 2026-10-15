/// Parameter key/value map accepted by backend-neutral validation.
pub type ParameterValues = std::collections::HashMap<String, String>;

/// Metadata storage map keyed by transformation name.
pub type MetadataIndex = std::collections::HashMap<String, TransformationMetadata>;
type MetadataStorage = std::sync::Arc<std::sync::RwLock<MetadataIndex>>;

/// Runtime bounds for a metadata registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistryLimits {
    pub max_entries: u32,
    pub max_name_bytes: u32,
}

/// Explicit registry bounds for tests or embedded runtimes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistryLimitValues {
    pub max_entries: u32,
    pub max_name_bytes: u32,
}

impl RegistryLimits {
    /// Default registry bounds shared with plugin and contract generation policy.
    pub const DEFAULT: Self = Self {
        max_entries: seaglass_registry_model::limits::MAX_REGISTRY_ENTRIES,
        max_name_bytes: seaglass_registry_model::limits::MAX_TRANSFORMATION_NAME_BYTES,
    };

    /// Build explicit bounds for tests or embedded runtimes.
    pub const fn new(values: RegistryLimitValues) -> Self {
        Self {
            max_entries: values.max_entries,
            max_name_bytes: values.max_name_bytes,
        }
    }
}

impl Default for RegistryLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::usize_in_public_api,
        reason = "this compatibility conversion ends at a Rust collection capacity boundary"
    )
)]
pub fn limit_as_usize(bounded_value: u32) -> usize {
    match usize::try_from(bounded_value) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    }
}

/// Registry operation errors that do not mention a backend.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum TransformRegistryError {
    #[error("registry lock poisoned")]
    LockPoisoned,

    #[error("transformation '{name}' not found in registry")]
    TransformationNotFound { name: String },

    #[error("transformation name must not be empty")]
    EmptyTransformationName,

    #[error("transformation name '{name}' exceeds {max_bytes} bytes: {actual_bytes}")]
    TransformationNameTooLong {
        name: String,
        max_bytes: usize,
        actual_bytes: usize,
    },

    #[error("duplicate transformation metadata name: {name}")]
    DuplicateTransformationName { name: String },

    #[error("registry capacity {max_entries} reached while registering '{name}'")]
    RegistryCapacityReached { name: String, max_entries: usize },

    #[error("duplicate provider ABI name: {name}")]
    DuplicateProviderName { name: String },

    #[error("duplicate provider operation ABI name: {name}")]
    DuplicateProviderOperationName { name: String },

    #[error("duplicate provider source endpoint ABI identity: {provider}/{endpoint}")]
    DuplicateProviderSourceEndpointName { provider: String, endpoint: String },

    #[error("duplicate provider sink endpoint ABI identity: {provider}/{endpoint}")]
    DuplicateProviderSinkEndpointName { provider: String, endpoint: String },

    #[error("provider endpoint '{endpoint}' declared {actual:?}, expected {expected:?}")]
    ProviderEndpointModeMismatch {
        endpoint: String,
        expected: EndpointMode,
        actual: EndpointMode,
    },

    #[error("Extism/WASM plugin call '{function}' failed: {reason}")]
    ExtismAdapterFailed { function: String, reason: String },

    #[error("Extism/WASM provider must declare extism_wasm adapter, found {adapter}")]
    ExtismAdapterKindMismatch { adapter: String },

    #[error("Extism/WASM materialized run denied: {reason}")]
    ExtismRunDenied { reason: String },

    #[error("Extism/WASM endpoint call '{function}' denied: {reason}")]
    ExtismEndpointDenied { function: String, reason: String },

    #[error("Extism/WASM ABI payload for '{function}' is invalid: {reason}")]
    ExtismInvalidPayload { function: String, reason: String },

    #[error("local static-native endpoint call '{function}' denied: {reason}")]
    LocalEndpointDenied { function: String, reason: String },

    #[error("local static-native endpoint call '{function}' failed: {reason}")]
    LocalEndpointFailed { function: String, reason: String },

    #[error("parameter definition for transformation '{transformation}' is invalid: {reason}")]
    InvalidParameterSchema {
        transformation: String,
        reason: String,
    },

    #[error("required parameter '{parameter}' is missing for transformation '{transformation}'")]
    MissingRequiredParameter {
        transformation: String,
        parameter: String,
    },
}

/// Result type for backend-neutral registry operations.
pub type RegistryResult<T> = Result<T, TransformRegistryError>;
