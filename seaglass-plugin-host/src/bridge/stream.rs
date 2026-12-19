//! Chunked streaming (`InvokeSourceNext` / `InvokeSinkBatch`) and source projection pushdown
//! for `ProcessPortHost` and `MultiProcessPortHost` with rolling BLAKE3 Merkle verification.

mod decode;
mod next;
mod sink;
mod source;
mod transform;

use seaglass_registry_model::{
    ProviderEndpointHost, ProviderEndpointRegistry, ProviderEndpointStreamHost,
};

pub(super) const MAX_STREAM_BATCHES: u64 = 16_384;

impl ProviderEndpointStreamHost for super::single::ProcessPortHost {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn supports_chunked_streaming(&self, provider: &str) -> bool {
        self.manifest.provider.name == provider
            && self.session_mode
                == seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson
            && self
                .manifest
                .provider
                .capabilities
                .contains(&seaglass_registry_model::ProviderCapability::ChunkedStreaming)
            && self
                .policy
                .allowed_capabilities
                .contains(&seaglass_registry_model::ProviderCapability::ChunkedStreaming)
    }

    fn source_stream(
        &self,
        stream_req: seaglass_registry_model::SourceStreamRequest,
        on_batch: &mut dyn FnMut(
            seaglass_registry_model::SourceBatch,
        )
            -> Result<(), seaglass_registry_model::ProviderDispatchError>,
    ) -> Result<
        seaglass_registry_model::SourceStreamSummary,
        seaglass_registry_model::ProviderDispatchError,
    > {
        let request = stream_req.request;
        debug_assert!(!request.endpoint.is_empty());
        let (_, endpoint) = self
            .resolve_source_endpoint(&request.provider, &request.endpoint)
            .ok_or_else(|| {
                seaglass_registry_model::ProviderDispatchError::provider(
                    "unregistered process-port source endpoint",
                )
            })?;
        super::policy::ensure_source_endpoint_capabilities(&endpoint)
            .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
        self.admit_endpoint(&endpoint, &request.allowed_capabilities)
            .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
        let effective_limits = super::policy::clamp_abi_limits(request.limits, self.policy.limits);
        if let Some(cols) = stream_req.projected_columns.as_deref() {
            seaglass_registry_model::validate_projected_columns(cols, effective_limits).map_err(
                |error| seaglass_registry_model::ProviderDispatchError::provider(error.message),
            )?;
        }
        let wire_request = seaglass_registry_model::ProcessPortRequest::InvokeSource {
            protocol_version: seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            provider: request.provider.clone(),
            endpoint: request.endpoint.clone(),
            params: request.params,
            limits: effective_limits,
            allowed_capabilities: request.allowed_capabilities,
            projected_columns: stream_req.projected_columns,
        };
        source::execute_batches(
            self,
            source::InitialDispatch {
                wire_request: &wire_request,
                provider: &request.provider,
                endpoint: &request.endpoint,
                effective_limits,
            },
            on_batch,
        )
    }

    fn sink_stream(
        &self,
        request: seaglass_registry_model::SinkStreamRequest,
        next_batch: &mut dyn FnMut(
            u64,
        ) -> Result<
            Option<(seaglass_registry_model::DataPlanePayload, bool)>,
            seaglass_registry_model::ProviderDispatchError,
        >,
    ) -> Result<
        seaglass_registry_model::SinkStreamSummary,
        seaglass_registry_model::ProviderDispatchError,
    > {
        debug_assert!(!request.endpoint.is_empty());
        if !self.supports_chunked_streaming(&request.provider) {
            return Err(seaglass_registry_model::ProviderDispatchError::provider(
                "process-port chunked sink streaming requires persistent_ndjson and chunked_streaming capability",
            ));
        }
        let (_, endpoint) = self
            .resolve_sink_endpoint(&request.provider, &request.endpoint)
            .ok_or_else(|| {
                seaglass_registry_model::ProviderDispatchError::provider(
                    "unregistered process-port sink endpoint",
                )
            })?;
        self.admit_endpoint(&endpoint, &request.allowed_capabilities)
            .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
        let effective_limits = super::policy::clamp_abi_limits(request.limits, self.policy.limits);
        sink::execute_chunked(self, &request, effective_limits, next_batch)
    }

    fn transform_stream(
        &self,
        request: seaglass_registry_model::TransformStreamRequest,
        next_batch: &mut dyn FnMut(
            u64,
        ) -> Result<
            Option<(seaglass_registry_model::DataPlanePayload, bool)>,
            seaglass_registry_model::ProviderDispatchError,
        >,
        on_batch: &mut dyn FnMut(
            seaglass_registry_model::TransformBatch,
        )
            -> Result<(), seaglass_registry_model::ProviderDispatchError>,
    ) -> Result<
        seaglass_registry_model::TransformStreamSummary,
        seaglass_registry_model::ProviderDispatchError,
    > {
        debug_assert!(!request.endpoint.is_empty());
        if !self.supports_chunked_streaming(&request.provider) {
            return Err(seaglass_registry_model::ProviderDispatchError::provider(
                "process-port chunked transform streaming requires persistent_ndjson and chunked_streaming capability",
            ));
        }
        let (_, endpoint) = self
            .resolve_transform_endpoint(&request.provider, &request.endpoint)
            .ok_or_else(|| {
                seaglass_registry_model::ProviderDispatchError::provider(
                    "unregistered process-port transform endpoint",
                )
            })?;
        super::policy::ensure_transform_endpoint_capabilities(&endpoint)
            .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
        self.admit_endpoint(&endpoint, &request.allowed_capabilities)
            .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
        let effective_limits = super::policy::clamp_abi_limits(request.limits, self.policy.limits);
        transform::execute_chunked(self, &request, effective_limits, next_batch, on_batch)
    }
}

impl ProviderEndpointStreamHost for super::composite::MultiProcessPortHost {
    fn supports_chunked_streaming(&self, provider: &str) -> bool {
        self.port_for(provider)
            .is_some_and(|port| port.supports_chunked_streaming(provider))
    }

    fn source_stream(
        &self,
        mut request: seaglass_registry_model::SourceStreamRequest,
        on_batch: &mut dyn FnMut(
            seaglass_registry_model::SourceBatch,
        )
            -> Result<(), seaglass_registry_model::ProviderDispatchError>,
    ) -> Result<
        seaglass_registry_model::SourceStreamSummary,
        seaglass_registry_model::ProviderDispatchError,
    > {
        let port = self.port_for(&request.request.provider).ok_or_else(|| {
            seaglass_registry_model::ProviderDispatchError::provider(
                "unregistered process-port source provider",
            )
        })?;
        let port_policy = port.endpoint_policy();
        request.request.limits =
            super::policy::clamp_abi_limits(request.request.limits, port_policy.limits);
        request.request.allowed_capabilities = super::router::intersect_capabilities(
            &request.request.allowed_capabilities,
            &port_policy.allowed_capabilities,
        );
        port.source_stream(request, on_batch)
    }

    fn sink_stream(
        &self,
        mut request: seaglass_registry_model::SinkStreamRequest,
        next_batch: &mut dyn FnMut(
            u64,
        ) -> Result<
            Option<(seaglass_registry_model::DataPlanePayload, bool)>,
            seaglass_registry_model::ProviderDispatchError,
        >,
    ) -> Result<
        seaglass_registry_model::SinkStreamSummary,
        seaglass_registry_model::ProviderDispatchError,
    > {
        let port = self.port_for(&request.provider).ok_or_else(|| {
            seaglass_registry_model::ProviderDispatchError::provider(
                "unregistered process-port sink provider",
            )
        })?;
        let port_policy = port.endpoint_policy();
        request.limits = super::policy::clamp_abi_limits(request.limits, port_policy.limits);
        request.allowed_capabilities = super::router::intersect_capabilities(
            &request.allowed_capabilities,
            &port_policy.allowed_capabilities,
        );
        port.sink_stream(request, next_batch)
    }

    fn transform_stream(
        &self,
        mut request: seaglass_registry_model::TransformStreamRequest,
        next_batch: &mut dyn FnMut(
            u64,
        ) -> Result<
            Option<(seaglass_registry_model::DataPlanePayload, bool)>,
            seaglass_registry_model::ProviderDispatchError,
        >,
        on_batch: &mut dyn FnMut(
            seaglass_registry_model::TransformBatch,
        )
            -> Result<(), seaglass_registry_model::ProviderDispatchError>,
    ) -> Result<
        seaglass_registry_model::TransformStreamSummary,
        seaglass_registry_model::ProviderDispatchError,
    > {
        let port = self.port_for(&request.provider).ok_or_else(|| {
            seaglass_registry_model::ProviderDispatchError::provider(
                "unregistered process-port transform provider",
            )
        })?;
        let port_policy = port.endpoint_policy();
        request.limits = super::policy::clamp_abi_limits(request.limits, port_policy.limits);
        request.allowed_capabilities = super::router::intersect_capabilities(
            &request.allowed_capabilities,
            &port_policy.allowed_capabilities,
        );
        port.transform_stream(request, next_batch, on_batch)
    }
}
