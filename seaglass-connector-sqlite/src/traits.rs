impl ProviderEndpointManifest for LocalSqliteIoProvider {
    fn endpoint_manifest(&mut self) -> RegistryResult<PluginManifest> {
        Ok(LocalSqliteIoProvider::manifest(self))
    }
}

impl ProviderSourceEndpoint for LocalSqliteIoProvider {
    fn dispatch_source_endpoint(
        &mut self,
        request: &SourceRequest,
    ) -> RegistryResult<SourceResponse> {
        LocalSqliteIoProvider::source(self, request)
    }
}

impl ProviderSinkEndpoint for LocalSqliteIoProvider {
    fn dispatch_sink_endpoint(&mut self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        LocalSqliteIoProvider::sink(self, request)
    }
}

impl ProviderEndpointPolicyAccess for LocalSqliteIoProvider {
    fn endpoint_limits(&self) -> AbiLimits {
        self.limits
    }

    fn endpoint_allowed_capabilities(&self) -> &[ProviderCapability] {
        &self.allowed_capabilities
    }
}
