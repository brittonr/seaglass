//! `ProviderEndpointDispatcher` implementation for `ProcessPortHost`.

use seaglass_registry_model::{ProviderEndpointDispatcher, ProviderEndpointRegistry};

impl ProviderEndpointDispatcher for super::single::ProcessPortHost {
    fn source(
        &self,
        request: seaglass_registry_model::SourceRequest,
    ) -> Result<
        seaglass_registry_model::SourceResponse,
        seaglass_registry_model::ProviderDispatchError,
    > {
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
        let wire_request = seaglass_registry_model::ProcessPortRequest::InvokeSource {
            protocol_version: seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            provider: request.provider,
            endpoint: request.endpoint,
            params: request.params,
            limits: effective_limits,
            allowed_capabilities: request.allowed_capabilities,
            projected_columns: None,
        };
        match self
            .call(&wire_request)
            .map_err(seaglass_registry_model::ProviderDispatchError::provider)?
        {
            seaglass_registry_model::ProcessPortResponse::InvokeSource {
                output,
                output_schema,
                receipt,
                ..
            } => {
                if output.is_final == Some(false) {
                    return Err(seaglass_registry_model::ProviderDispatchError::provider(
                        "process-port invoke_source returned chunked stream on non-streaming dispatch",
                    ));
                }
                super::policy::validate_source_output_schema(&output_schema)
                    .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
                seaglass_registry_model::validate_provenance_edges(
                    &receipt.provenance_edges,
                    effective_limits,
                )
                .map_err(|error| {
                    seaglass_registry_model::ProviderDispatchError::provider(error.message)
                })?;
                let child_pid = self.persistent_child_pid();
                let data_plane = self.decode_inbound_payload(
                    output,
                    effective_limits,
                    "invoke_source",
                    child_pid,
                )?;
                if receipt.status == seaglass_registry_model::ExecutionReceiptStatus::Succeeded
                    && data_plane.bytes.is_none()
                {
                    return Err(seaglass_registry_model::ProviderDispatchError::provider(
                        "process-port invoke_source succeeded without data-plane payload bytes",
                    ));
                }
                debug_assert!(
                    receipt.status != seaglass_registry_model::ExecutionReceiptStatus::Succeeded
                        || data_plane.bytes.is_some()
                );
                Ok(seaglass_registry_model::SourceResponse {
                    output: data_plane,
                    output_schema,
                    receipt,
                })
            }
            seaglass_registry_model::ProcessPortResponse::Error { message, .. } => Err(
                seaglass_registry_model::ProviderDispatchError::provider(message),
            ),
            seaglass_registry_model::ProcessPortResponse::Manifest { .. }
            | seaglass_registry_model::ProcessPortResponse::PlanSink { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSink { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSinkBatch { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSourceNext { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeTransform { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeTransformBatch { .. } => {
                Err(seaglass_registry_model::ProviderDispatchError::provider(
                    "process-port returned unexpected response to invoke_source",
                ))
            }
        }
    }

    fn sink(
        &self,
        request: seaglass_registry_model::SinkRequest,
    ) -> Result<seaglass_registry_model::SinkResponse, seaglass_registry_model::ProviderDispatchError>
    {
        debug_assert!(!request.endpoint.is_empty());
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
        let (wire_payload, handoff_guard) =
            self.prepare_outbound_payload(&request.input, effective_limits)?;
        let inherited_fd = handoff_guard
            .as_ref()
            .and_then(super::payload::OutboundHandoffGuard::inherited_fd);
        let wire_request = seaglass_registry_model::ProcessPortRequest::InvokeSink {
            protocol_version: seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            provider: request.provider,
            endpoint: request.endpoint,
            params: request.params,
            input: wire_payload,
            limits: effective_limits,
            allowed_capabilities: request.allowed_capabilities,
        };
        let response = self
            .call_with_inherited_fd(&wire_request, inherited_fd)
            .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
        debug_assert!(effective_limits.max_payload_bytes <= self.policy.limits.max_payload_bytes);
        match response {
            seaglass_registry_model::ProcessPortResponse::InvokeSink { receipt, .. } => {
                seaglass_registry_model::validate_provenance_edges(
                    &receipt.provenance_edges,
                    effective_limits,
                )
                .map_err(|error| {
                    seaglass_registry_model::ProviderDispatchError::provider(error.message)
                })?;
                Ok(seaglass_registry_model::SinkResponse { receipt })
            }
            seaglass_registry_model::ProcessPortResponse::Error { message, .. } => Err(
                seaglass_registry_model::ProviderDispatchError::provider(message),
            ),
            seaglass_registry_model::ProcessPortResponse::Manifest { .. }
            | seaglass_registry_model::ProcessPortResponse::PlanSink { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSinkBatch { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSource { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSourceNext { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeTransform { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeTransformBatch { .. } => {
                Err(seaglass_registry_model::ProviderDispatchError::provider(
                    "process-port returned unexpected response to invoke_sink",
                ))
            }
        }
    }

    fn transform(
        &self,
        request: seaglass_registry_model::TransformRequest,
    ) -> Result<
        seaglass_registry_model::TransformResponse,
        seaglass_registry_model::ProviderDispatchError,
    > {
        debug_assert!(!request.endpoint.is_empty());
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
        let (wire_payload, handoff_guard) =
            self.prepare_outbound_payload(&request.input, effective_limits)?;
        let inherited_fd = handoff_guard
            .as_ref()
            .and_then(super::payload::OutboundHandoffGuard::inherited_fd);
        let wire_request = seaglass_registry_model::ProcessPortRequest::InvokeTransform {
            protocol_version: seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            provider: request.provider,
            endpoint: request.endpoint,
            params: request.params,
            input: wire_payload,
            limits: effective_limits,
            allowed_capabilities: request.allowed_capabilities,
        };
        match self
            .call_with_inherited_fd(&wire_request, inherited_fd)
            .map_err(seaglass_registry_model::ProviderDispatchError::provider)?
        {
            seaglass_registry_model::ProcessPortResponse::InvokeTransform {
                output,
                output_schema,
                receipt,
                ..
            } => {
                super::policy::validate_source_output_schema(&output_schema)
                    .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
                seaglass_registry_model::validate_provenance_edges(
                    &receipt.provenance_edges,
                    effective_limits,
                )
                .map_err(|error| {
                    seaglass_registry_model::ProviderDispatchError::provider(error.message)
                })?;
                let child_pid = self.persistent_child_pid();
                let data_plane = self.decode_inbound_payload(
                    output,
                    effective_limits,
                    "invoke_transform",
                    child_pid,
                )?;
                if receipt.status == seaglass_registry_model::ExecutionReceiptStatus::Succeeded
                    && data_plane.bytes.is_none()
                {
                    return Err(seaglass_registry_model::ProviderDispatchError::provider(
                        "process-port invoke_transform succeeded without data-plane payload bytes",
                    ));
                }
                debug_assert!(
                    receipt.status != seaglass_registry_model::ExecutionReceiptStatus::Succeeded
                        || data_plane.bytes.is_some()
                );
                Ok(seaglass_registry_model::TransformResponse {
                    output: data_plane,
                    output_schema,
                    receipt,
                })
            }
            seaglass_registry_model::ProcessPortResponse::Error { message, .. } => Err(
                seaglass_registry_model::ProviderDispatchError::provider(message),
            ),
            seaglass_registry_model::ProcessPortResponse::Manifest { .. }
            | seaglass_registry_model::ProcessPortResponse::PlanSink { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSink { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSinkBatch { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSource { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSourceNext { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeTransformBatch { .. } => {
                Err(seaglass_registry_model::ProviderDispatchError::provider(
                    "process-port returned unexpected response to invoke_transform",
                ))
            }
        }
    }
}
