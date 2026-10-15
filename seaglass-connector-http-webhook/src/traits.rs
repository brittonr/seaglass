impl<C> ProviderEndpointManifest for HttpWebhookIoProvider<C>
where
    C: HttpWebhookClient,
{
    fn endpoint_manifest(&mut self) -> RegistryResult<PluginManifest> {
        Ok(HttpWebhookIoProvider::manifest(self))
    }
}

impl<C> ProviderSourceEndpoint for HttpWebhookIoProvider<C>
where
    C: HttpWebhookClient,
{
    fn dispatch_source_endpoint(
        &mut self,
        request: &SourceRequest,
    ) -> RegistryResult<SourceResponse> {
        HttpWebhookIoProvider::source(self, request)
    }
}

impl<C> ProviderSinkEndpoint for HttpWebhookIoProvider<C>
where
    C: HttpWebhookClient,
{
    fn dispatch_sink_endpoint(&mut self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        HttpWebhookIoProvider::sink(self, request)
    }
}

impl<C> ProviderEndpointPolicyAccess for HttpWebhookIoProvider<C> {
    fn endpoint_limits(&self) -> AbiLimits {
        self.limits
    }

    fn endpoint_allowed_capabilities(&self) -> &[ProviderCapability] {
        &self.allowed_capabilities
    }
}
