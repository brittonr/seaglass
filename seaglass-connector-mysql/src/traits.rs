impl<C> ProviderEndpointManifest for MysqlIoProvider<C>
where
    C: MysqlClient,
{
    fn endpoint_manifest(&mut self) -> RegistryResult<PluginManifest> {
        Ok(MysqlIoProvider::manifest(self))
    }
}

impl<C> ProviderSourceEndpoint for MysqlIoProvider<C>
where
    C: MysqlClient,
{
    fn dispatch_source_endpoint(
        &mut self,
        request: &SourceRequest,
    ) -> RegistryResult<SourceResponse> {
        MysqlIoProvider::source(self, request)
    }
}

impl<C> ProviderSinkEndpoint for MysqlIoProvider<C>
where
    C: MysqlClient,
{
    fn dispatch_sink_endpoint(&mut self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        MysqlIoProvider::sink(self, request)
    }
}

impl<C> ProviderEndpointPolicyAccess for MysqlIoProvider<C> {
    fn endpoint_limits(&self) -> AbiLimits {
        self.limits
    }

    fn endpoint_allowed_capabilities(&self) -> &[ProviderCapability] {
        &self.allowed_capabilities
    }
}
