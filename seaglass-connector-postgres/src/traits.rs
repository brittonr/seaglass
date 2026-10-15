impl<C> ProviderEndpointManifest for PostgresIoProvider<C>
where
    C: PostgresClient,
{
    fn endpoint_manifest(&mut self) -> RegistryResult<PluginManifest> {
        Ok(PostgresIoProvider::manifest(self))
    }
}

impl<C> ProviderSourceEndpoint for PostgresIoProvider<C>
where
    C: PostgresClient,
{
    fn dispatch_source_endpoint(
        &mut self,
        request: &SourceRequest,
    ) -> RegistryResult<SourceResponse> {
        PostgresIoProvider::source(self, request)
    }
}

impl<C> ProviderSinkEndpoint for PostgresIoProvider<C>
where
    C: PostgresClient,
{
    fn dispatch_sink_endpoint(&mut self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        PostgresIoProvider::sink(self, request)
    }
}

impl<C> ProviderEndpointPolicyAccess for PostgresIoProvider<C> {
    fn endpoint_limits(&self) -> AbiLimits {
        self.limits
    }

    fn endpoint_allowed_capabilities(&self) -> &[ProviderCapability] {
        &self.allowed_capabilities
    }
}
