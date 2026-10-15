impl<C> ProviderEndpointManifest for S3ObjectStoreIoProvider<C>
where
    C: S3ObjectStoreClient,
{
    fn endpoint_manifest(&mut self) -> RegistryResult<PluginManifest> {
        Ok(S3ObjectStoreIoProvider::manifest(self))
    }
}

impl<C> ProviderSourceEndpoint for S3ObjectStoreIoProvider<C>
where
    C: S3ObjectStoreClient,
{
    fn dispatch_source_endpoint(
        &mut self,
        request: &SourceRequest,
    ) -> RegistryResult<SourceResponse> {
        S3ObjectStoreIoProvider::source(self, request)
    }
}

impl<C> ProviderSinkEndpoint for S3ObjectStoreIoProvider<C>
where
    C: S3ObjectStoreClient,
{
    fn dispatch_sink_endpoint(&mut self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        S3ObjectStoreIoProvider::sink(self, request)
    }
}

impl<C> ProviderEndpointPolicyAccess for S3ObjectStoreIoProvider<C> {
    fn endpoint_limits(&self) -> AbiLimits {
        self.limits
    }

    fn endpoint_allowed_capabilities(&self) -> &[ProviderCapability] {
        &self.allowed_capabilities
    }
}
