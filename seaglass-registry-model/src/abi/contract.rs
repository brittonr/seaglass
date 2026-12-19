/// Deterministically migrate decoded manifest metadata to a host-accepted ABI version.
pub fn migrate_manifest_abi_version(
    manifest: &PluginManifest,
    target_version: &str,
    policy: &AbiVersionPolicy,
) -> Result<PluginManifest, AbiVersionDiagnostic> {
    let source_decision = evaluate_abi_version(&manifest.abi_version, policy);
    if !source_decision.accepted {
        return Err(first_abi_diagnostic(source_decision));
    }
    let target_decision = evaluate_abi_version(target_version, policy);
    if !target_decision.accepted {
        return Err(first_abi_diagnostic(target_decision));
    }
    let mut migrated = manifest.clone();
    migrated.abi_version = target_version.to_string();
    Ok(migrated)
}

fn first_abi_diagnostic(decision: AbiVersionDecision) -> AbiVersionDiagnostic {
    let mut diagnostics = decision.diagnostics.into_iter();
    if let Some(diagnostic) = diagnostics.next() {
        return diagnostic;
    }
    AbiVersionDiagnostic {
        code: "abi_version_missing_diagnostic".to_string(),
        message: "ABI version decision did not include a diagnostic".to_string(),
        next_step: "report the ABI policy mismatch".to_string(),
    }
}

/// Registry view needed by source/sink/transform I/O provider boundaries.
pub trait ProviderEndpointRegistry {
    /// Resolve a source endpoint to the owning provider manifest and endpoint metadata.
    fn resolve_source_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)>;

    /// Resolve a sink endpoint to the owning provider manifest and endpoint metadata.
    fn resolve_sink_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)>;

    /// Resolve a mid-pipeline transform endpoint to the owning provider manifest and metadata.
    fn resolve_transform_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)>;
}

/// Runtime dispatch seam for invoking provider source/sink/transform endpoints.
pub trait ProviderEndpointDispatcher {
    /// Invoke a source endpoint after the pipeline boundary has resolved it.
    fn source(&self, request: SourceRequest) -> Result<SourceResponse, ProviderDispatchError>;

    /// Invoke a sink endpoint after the pipeline boundary has resolved it.
    fn sink(&self, request: SinkRequest) -> Result<SinkResponse, ProviderDispatchError>;

    /// Invoke a mid-pipeline transform endpoint after the pipeline boundary has resolved it.
    fn transform(
        &self,
        request: TransformRequest,
    ) -> Result<TransformResponse, ProviderDispatchError>;
}

/// Structured provider dispatch failure surfaced at the pipeline boundary.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderDispatchError {
    /// The provider dispatcher rejected or failed the endpoint call.
    #[error("provider endpoint dispatch failed: {0}")]
    Provider(String),
}

impl ProviderDispatchError {
    /// Wrap a provider-specific failure without exposing backend handles.
    pub fn provider(error: impl ToString) -> Self {
        Self::Provider(error.to_string())
    }
}

/// Host-owned policy for a source/sink provider endpoint call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderEndpointPolicy {
    /// ABI limits applied to the provider request.
    pub limits: AbiLimits,
    /// Capabilities explicitly allowed for this invocation.
    pub allowed_capabilities: Vec<ProviderCapability>,
}

impl ProviderEndpointPolicy {
    /// Construct an endpoint policy from explicit host-owned limits and capabilities.
    pub fn new(limits: AbiLimits, allowed_capabilities: Vec<ProviderCapability>) -> Self {
        Self {
            limits,
            allowed_capabilities,
        }
    }
}

/// Backend-neutral rejection from host-owned endpoint admission.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderHostError {
    /// The requested invocation does not meet host configuration requirements.
    #[error("{0}")]
    Configuration(String),
    /// The requested invocation violates an authority or resource boundary.
    #[error("{0}")]
    BoundaryViolation(String),
}

/// An independently authorized provider host; never reconstructed from a pipeline.
///
/// This contract contains no execution backend. Implementations own dispatch effects
/// and must derive authority, admission facts, and limits from host configuration.
pub trait ProviderEndpointHost:
    ProviderEndpointRegistry + ProviderEndpointDispatcher + std::fmt::Debug + Send + Sync
{
    fn endpoint_policy(&self) -> ProviderEndpointPolicy;

    /// Return the policy scoped to one provider when a composite host authorizes multiple ports.
    fn endpoint_policy_for_provider(&self, provider: &str) -> ProviderEndpointPolicy;

    /// Validate a resolved source invocation without dispatch or filesystem effects.
    /// Every host must enforce its own path/format restrictions before dispatch.
    fn validate_source_invocation(
        &self,
        endpoint: &seaglass_kernel::pipeline::ProviderEndpointSpec,
        params: &std::collections::BTreeMap<String, AbiValue>,
    ) -> Result<(), ProviderHostError>;

    /// Supply real host authority and bounded, redacted sink admission facts.
    fn sink_facts(
        &self,
        endpoint: &seaglass_kernel::pipeline::ProviderEndpointSpec,
        max_rows: u64,
        max_bytes: u64,
    ) -> Result<SharedSinkPolicyFacts, ProviderHostError>;

    /// Validate a resolved transform invocation without dispatch or filesystem effects.
    fn validate_transform_invocation(
        &self,
        endpoint: &seaglass_kernel::pipeline::ProviderEndpointSpec,
        params: &std::collections::BTreeMap<String, AbiValue>,
    ) -> Result<(), ProviderHostError>;

    /// Preferred data-plane wire format for one provider (defaults to `Parquet` for v1 compat).
    fn preferred_data_plane_format(&self, provider: &str) -> DataPlaneFormat;

    /// Optional streaming and source projection extension when supported by this host.
    fn stream_host(&self) -> Option<&dyn ProviderEndpointStreamHost>;
}

/// Streaming and projection-pushdown extension implemented by hosts that support
/// chunked streaming RPCs or source column projection pushdown.
pub trait ProviderEndpointStreamHost: std::fmt::Debug + Send + Sync {
    /// Returns whether `provider` is configured and authorized for chunked streaming RPCs.
    fn supports_chunked_streaming(&self, provider: &str) -> bool;

    /// Invoke a source endpoint with optional projection pushdown and chunked streaming.
    fn source_stream(
        &self,
        request: SourceStreamRequest,
        on_batch: &mut dyn FnMut(SourceBatch) -> Result<(), ProviderDispatchError>,
    ) -> Result<SourceStreamSummary, ProviderDispatchError>;

    /// Invoke a chunked sink endpoint, pulling bounded batches one at a time via `next_batch`.
    ///
    /// `next_batch(batch_index)` returns `Ok(Some((payload, is_final)))` for each batch
    /// or `Ok(None)` when no more batches remain.
    fn sink_stream(
        &self,
        request: SinkStreamRequest,
        next_batch: &mut dyn FnMut(
            u64,
        ) -> Result<
            Option<(DataPlanePayload, bool)>,
            ProviderDispatchError,
        >,
    ) -> Result<SinkStreamSummary, ProviderDispatchError>;

    /// Invoke a chunked mid-pipeline transform endpoint, pulling bounded input batches
    /// via `next_batch` and emitting verified output batches to `on_batch`.
    fn transform_stream(
        &self,
        request: TransformStreamRequest,
        next_batch: &mut dyn FnMut(
            u64,
        ) -> Result<
            Option<(DataPlanePayload, bool)>,
            ProviderDispatchError,
        >,
        on_batch: &mut dyn FnMut(TransformBatch) -> Result<(), ProviderDispatchError>,
    ) -> Result<TransformStreamSummary, ProviderDispatchError>;
}

/// A caller-owned capability. Pointer equality preserves request identity; it
/// does not grant authority to a second host reconstructed from durable data.
#[derive(Debug, Clone)]
pub struct ProviderHostCapability(pub std::sync::Arc<dyn ProviderEndpointHost>);

impl PartialEq for ProviderHostCapability {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for ProviderHostCapability {}
