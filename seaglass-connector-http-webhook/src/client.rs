pub trait HttpWebhookClient {
    fn read(
        &self,
        target: &HttpWebhookRequestTarget<'_>,
        format: DataPlaneFormat,
    ) -> RegistryResult<HttpWebhookMaterial>;

    fn deliver(
        &self,
        target: &HttpWebhookRequestTarget<'_>,
        input: &DataPlanePayload,
    ) -> RegistryResult<HttpWebhookMaterial>;
}

#[derive(Debug, Clone)]
pub struct HttpWebhookIoProvider<C> {
    client: C,
    policy: HttpWebhookConnectorPolicy,
    limits: AbiLimits,
    allowed_capabilities: Vec<ProviderCapability>,
}
