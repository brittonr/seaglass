macro_rules! http_composition_methods {
    () => {
        pub fn new(
            client: C,
            policy: HttpWebhookConnectorPolicy,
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

        pub fn manifest(&self) -> PluginManifest {
            PluginManifest {
                abi_version: PLUGIN_ABI_VERSION.to_string(),
                provider: ProviderMetadata {
                    name: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                    version: env!("CARGO_PKG_VERSION").to_string(),
                    display_name: "Seaglass HTTP/webhook".to_string(),
                    description: "Experimental HTTP/webhook source/sink provider".to_string(),
                    adapter: ProviderAdapterKind::TrustedNative,
                    capabilities: vec![
                        ProviderCapability::SourceRead,
                        ProviderCapability::SinkWrite,
                        ProviderCapability::Network,
                        ProviderCapability::CredentialRef,
                    ],
                },
                operations: Vec::new(),
                source_endpoints: vec![http_webhook_endpoint(
                    HTTP_WEBHOOK_SOURCE_ENDPOINT,
                    EndpointMode::Source,
                    ProviderCapability::SourceRead,
                )],
                sink_endpoints: vec![http_webhook_endpoint(
                    HTTP_WEBHOOK_SINK_ENDPOINT,
                    EndpointMode::Sink,
                    ProviderCapability::SinkWrite,
                )],
                transform_endpoints: Vec::new(),
            }
        }
    };
}
