//! Provider registry, dispatcher, and host trait routing for `MultiProcessPortHost`.

use seaglass_registry_model::{
    ProviderEndpointDispatcher, ProviderEndpointHost, ProviderEndpointRegistry,
};

impl ProviderEndpointRegistry for super::composite::MultiProcessPortHost {
    fn resolve_source_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(
        seaglass_registry_model::PluginManifest,
        seaglass_registry_model::EndpointMetadata,
    )> {
        self.port_for(provider)?
            .resolve_source_endpoint(provider, endpoint)
    }

    fn resolve_sink_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(
        seaglass_registry_model::PluginManifest,
        seaglass_registry_model::EndpointMetadata,
    )> {
        self.port_for(provider)?
            .resolve_sink_endpoint(provider, endpoint)
    }

    fn resolve_transform_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(
        seaglass_registry_model::PluginManifest,
        seaglass_registry_model::EndpointMetadata,
    )> {
        self.port_for(provider)?
            .resolve_transform_endpoint(provider, endpoint)
    }
}

impl ProviderEndpointDispatcher for super::composite::MultiProcessPortHost {
    fn source(
        &self,
        mut request: seaglass_registry_model::SourceRequest,
    ) -> Result<
        seaglass_registry_model::SourceResponse,
        seaglass_registry_model::ProviderDispatchError,
    > {
        let port = self.port_for(&request.provider).ok_or_else(|| {
            seaglass_registry_model::ProviderDispatchError::provider(
                "unregistered process-port source provider",
            )
        })?;
        let port_policy = port.endpoint_policy();
        request.limits = super::policy::clamp_abi_limits(request.limits, port_policy.limits);
        request.allowed_capabilities = intersect_capabilities(
            &request.allowed_capabilities,
            &port_policy.allowed_capabilities,
        );
        port.source(request)
    }

    fn sink(
        &self,
        mut request: seaglass_registry_model::SinkRequest,
    ) -> Result<seaglass_registry_model::SinkResponse, seaglass_registry_model::ProviderDispatchError>
    {
        let port = self.port_for(&request.provider).ok_or_else(|| {
            seaglass_registry_model::ProviderDispatchError::provider(
                "unregistered process-port sink provider",
            )
        })?;
        let port_policy = port.endpoint_policy();
        request.limits = super::policy::clamp_abi_limits(request.limits, port_policy.limits);
        request.allowed_capabilities = intersect_capabilities(
            &request.allowed_capabilities,
            &port_policy.allowed_capabilities,
        );
        port.sink(request)
    }

    fn transform(
        &self,
        mut request: seaglass_registry_model::TransformRequest,
    ) -> Result<
        seaglass_registry_model::TransformResponse,
        seaglass_registry_model::ProviderDispatchError,
    > {
        let port = self.port_for(&request.provider).ok_or_else(|| {
            seaglass_registry_model::ProviderDispatchError::provider(
                "unregistered process-port transform provider",
            )
        })?;
        let port_policy = port.endpoint_policy();
        request.limits = super::policy::clamp_abi_limits(request.limits, port_policy.limits);
        request.allowed_capabilities = intersect_capabilities(
            &request.allowed_capabilities,
            &port_policy.allowed_capabilities,
        );
        port.transform(request)
    }
}

impl ProviderEndpointHost for super::composite::MultiProcessPortHost {
    fn endpoint_policy(&self) -> seaglass_registry_model::ProviderEndpointPolicy {
        self.envelope_policy.clone()
    }

    fn endpoint_policy_for_provider(
        &self,
        provider: &str,
    ) -> seaglass_registry_model::ProviderEndpointPolicy {
        self.port_for(provider)
            .map(ProviderEndpointHost::endpoint_policy)
            .unwrap_or_else(|| self.envelope_policy.clone())
    }

    fn validate_source_invocation(
        &self,
        endpoint: &seaglass_registry_model::ProviderEndpointSpec,
        params: &std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>,
    ) -> Result<(), seaglass_registry_model::ProviderHostError> {
        let port = self.port_for(endpoint.provider()).ok_or_else(|| {
            seaglass_registry_model::ProviderHostError::Configuration(
                "unregistered process-port source provider".to_string(),
            )
        })?;
        port.validate_source_invocation(endpoint, params)
    }

    fn sink_facts(
        &self,
        endpoint: &seaglass_registry_model::ProviderEndpointSpec,
        max_rows: u64,
        max_bytes: u64,
    ) -> Result<
        seaglass_registry_model::SharedSinkPolicyFacts,
        seaglass_registry_model::ProviderHostError,
    > {
        let port = self.port_for(endpoint.provider()).ok_or_else(|| {
            seaglass_registry_model::ProviderHostError::Configuration(
                "unregistered process-port sink provider".to_string(),
            )
        })?;
        port.sink_facts(endpoint, max_rows, max_bytes)
    }

    fn validate_transform_invocation(
        &self,
        endpoint: &seaglass_registry_model::ProviderEndpointSpec,
        params: &std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>,
    ) -> Result<(), seaglass_registry_model::ProviderHostError> {
        let port = self.port_for(endpoint.provider()).ok_or_else(|| {
            seaglass_registry_model::ProviderHostError::Configuration(
                "unregistered process-port transform provider".to_string(),
            )
        })?;
        port.validate_transform_invocation(endpoint, params)
    }

    fn preferred_data_plane_format(
        &self,
        provider: &str,
    ) -> seaglass_registry_model::DataPlaneFormat {
        self.port_for(provider)
            .map(super::single::ProcessPortHost::preferred_format)
            .unwrap_or(seaglass_registry_model::DataPlaneFormat::Parquet)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn stream_host(&self) -> Option<&dyn seaglass_registry_model::ProviderEndpointStreamHost> {
        Some(self)
    }
}

pub(crate) fn intersect_capabilities(
    requested: &[seaglass_registry_model::ProviderCapability],
    port_allowed: &[seaglass_registry_model::ProviderCapability],
) -> Vec<seaglass_registry_model::ProviderCapability> {
    let mut intersection: Vec<seaglass_registry_model::ProviderCapability> = requested
        .iter()
        .copied()
        .filter(|cap| port_allowed.contains(cap))
        .collect();
    intersection.sort();
    intersection.dedup();
    intersection
}
