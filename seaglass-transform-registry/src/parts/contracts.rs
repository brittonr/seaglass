/// Metadata provider abstraction for compatibility adapters.
pub trait TransformationMetadataProvider {
    fn metadata(&self) -> TransformationMetadata;
}

/// Backend-neutral registry behavior.
pub trait TransformationMetadataRegistry {
    fn register_metadata(&self, metadata: TransformationMetadata) -> RegistryResult<()>;
    fn get_metadata(&self, name: &str) -> RegistryResult<Option<TransformationMetadata>>;
    fn require_metadata(&self, name: &str) -> RegistryResult<TransformationMetadata>;
    fn list_metadata(&self) -> RegistryResult<Vec<TransformationMetadata>>;
    fn list_metadata_by_category(
        &self,
        category: &TransformationCategory,
    ) -> RegistryResult<Vec<TransformationMetadata>>;
}

/// Provider endpoint manifest capability shared by native and WASM adapters.
pub trait ProviderEndpointManifest {
    /// Load or construct the provider manifest before registration.
    fn endpoint_manifest(&mut self) -> RegistryResult<PluginManifest>;
}

/// Provider endpoint source capability shared across source providers.
pub trait ProviderSourceEndpoint {
    /// Dispatch a source request after shared policy checks have run.
    fn dispatch_source_endpoint(
        &mut self,
        request: &SourceRequest,
    ) -> RegistryResult<SourceResponse>;
}

/// Provider endpoint sink capability shared across sink providers.
pub trait ProviderSinkEndpoint {
    /// Dispatch a sink request after shared policy checks have run.
    fn dispatch_sink_endpoint(&mut self, request: &SinkRequest) -> RegistryResult<SinkResponse>;
}

/// Host-owned endpoint policy and ABI limits exposed for common dispatch code.
pub trait ProviderEndpointPolicyAccess {
    /// Configured ABI limits for this provider instance.
    fn endpoint_limits(&self) -> AbiLimits;

    /// Host-approved capabilities for this provider instance.
    fn endpoint_allowed_capabilities(&self) -> &[ProviderCapability];
}

/// Object-safe endpoint provider composed from the focused endpoint capabilities.
pub trait ProviderEndpointProvider:
    ProviderEndpointManifest
    + ProviderSourceEndpoint
    + ProviderSinkEndpoint
    + ProviderEndpointPolicyAccess
{
}

impl<T> ProviderEndpointProvider for T where
    T: ProviderEndpointManifest
        + ProviderSourceEndpoint
        + ProviderSinkEndpoint
        + ProviderEndpointPolicyAccess
{
}

/// Static-native loader that exposes in-process built-ins as an ABI manifest.
#[derive(Debug, Clone)]
pub struct StaticNativeProviderLoader {
    provider: ProviderMetadata,
}

impl StaticNativeProviderLoader {
    /// Create a static-native loader with default built-in provider metadata.
    pub fn builtin() -> Self {
        Self::new(ProviderMetadata {
            name: "seaglass-builtins".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            display_name: "Seaglass built-ins".to_string(),
            description: "Static native Seaglass transformations".to_string(),
            adapter: ProviderAdapterKind::StaticNative,
            capabilities: vec![ProviderCapability::PureTransformPlan],
        })
    }

    /// Create a loader for an explicit static-native provider identity.
    pub const fn new(provider: ProviderMetadata) -> Self {
        Self { provider }
    }

    /// Provider metadata used for generated manifests.
    pub const fn provider(&self) -> &ProviderMetadata {
        &self.provider
    }

    /// Load a backend-neutral ABI manifest from existing metadata registry entries.
    pub fn load_manifest(
        &self,
        registry: &impl TransformationMetadataRegistry,
    ) -> RegistryResult<PluginManifest> {
        let operations = registry
            .list_metadata()?
            .iter()
            .map(operation_metadata_from_registry_metadata)
            .collect();

        Ok(PluginManifest {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider: self.provider.clone(),
            operations,
            source_endpoints: Vec::new(),
            sink_endpoints: Vec::new(),
            transform_endpoints: Vec::new(),
        })
    }
}
