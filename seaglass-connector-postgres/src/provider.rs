/// Static-native Postgres source/sink provider behind a host-owned client seam.
#[derive(Debug, Clone)]
pub struct PostgresIoProvider<C> {
    pub(crate) client: C,
    policy: PostgresConnectorPolicy,
    limits: AbiLimits,
    allowed_capabilities: Vec<ProviderCapability>,
}

impl<C> PostgresIoProvider<C>
where
    C: PostgresClient,
{
    /// Create a Postgres provider from a pre-authorized client seam and policy.
    pub fn new(
        client: C,
        policy: PostgresConnectorPolicy,
        limits: AbiLimits,
        allowed_capabilities: Vec<ProviderCapability>,
    ) -> Self {
        Self {
            client,
            policy,
            limits,
            allowed_capabilities,
        }
    }

    /// Return provider manifest metadata for Postgres source/sink endpoints.
    pub fn manifest(&self) -> PluginManifest {
        PluginManifest {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider: ProviderMetadata {
                name: POSTGRES_PROVIDER_NAME.to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                display_name: "Seaglass Postgres database".to_string(),
                description: "Experimental Postgres source/sink provider".to_string(),
                adapter: ProviderAdapterKind::TrustedNative,
                capabilities: vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::SinkWrite,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                    ProviderCapability::TransactionalWrite,
                ],
            },
            operations: Vec::new(),
            source_endpoints: vec![postgres_endpoint(
                POSTGRES_SOURCE_ENDPOINT,
                EndpointMode::Source,
                ProviderCapability::SourceRead,
            )],
            sink_endpoints: vec![postgres_endpoint(
                POSTGRES_SINK_ENDPOINT,
                EndpointMode::Sink,
                ProviderCapability::SinkWrite,
            )],
            transform_endpoints: Vec::new(),
        }
    }
}
