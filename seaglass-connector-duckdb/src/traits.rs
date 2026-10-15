#[cfg(feature = "duckdb-adapter")]
impl ProviderEndpointManifest for LocalDuckDbIoProvider {
    fn endpoint_manifest(&mut self) -> RegistryResult<PluginManifest> {
        Ok(LocalDuckDbIoProvider::manifest(self))
    }
}

#[cfg(feature = "duckdb-adapter")]
impl ProviderSourceEndpoint for LocalDuckDbIoProvider {
    fn dispatch_source_endpoint(
        &mut self,
        request: &SourceRequest,
    ) -> RegistryResult<SourceResponse> {
        LocalDuckDbIoProvider::source(self, request)
    }
}

#[cfg(feature = "duckdb-adapter")]
impl ProviderSinkEndpoint for LocalDuckDbIoProvider {
    fn dispatch_sink_endpoint(&mut self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        LocalDuckDbIoProvider::sink(self, request)
    }
}

#[cfg(feature = "duckdb-adapter")]
impl ProviderEndpointPolicyAccess for LocalDuckDbIoProvider {
    fn endpoint_limits(&self) -> AbiLimits {
        self.limits
    }

    fn endpoint_allowed_capabilities(&self) -> &[ProviderCapability] {
        &self.allowed_capabilities
    }
}
