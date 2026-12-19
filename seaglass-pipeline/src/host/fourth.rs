type EndpointSpec = seaglass_kernel::pipeline::config::ProviderEndpointSpec;
type ExecError = crate::executor::ExecutorError;
type EndpointCapability = seaglass_registry_model::ProviderHostCapability;
type ProviderReceipt = seaglass_registry_model::ExecutionReceipt;

/// Preflight a source request before any provider or node effects.
pub fn validate_source(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
) -> Result<(), ExecError> {
    let policy = host.0.endpoint_policy_for_provider(endpoint.provider());
    let resolved = crate::provider_boundary::resolve_pipeline_source(
        &*host.0,
        crate::provider_boundary::ProviderEndpointInvocation::new(
            endpoint.provider(),
            endpoint.endpoint(),
            "io.source",
        ),
    )
    .ok_or_else(|| ExecError::Configuration("unregistered source endpoint".into()))?;
    let params = super::first::endpoint_params(endpoint, &resolved.endpoint, &policy)?;
    host.0
        .validate_source_invocation(endpoint, &params)
        .map_err(super::first::adapter_error_to_executor)?;
    Ok(())
}

/// Preflight a mid-pipeline provider transform request before any node effects.
pub fn validate_transform(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
) -> Result<(), ExecError> {
    let policy = host.0.endpoint_policy_for_provider(endpoint.provider());
    let resolved = crate::provider_boundary::resolve_pipeline_transform_endpoint(
        &*host.0,
        crate::provider_boundary::ProviderEndpointInvocation::new(
            endpoint.provider(),
            endpoint.endpoint(),
            "node.transform",
        ),
    )
    .ok_or_else(|| ExecError::Configuration("unregistered transform endpoint".into()))?;
    let params = super::first::endpoint_params(endpoint, &resolved.endpoint, &policy)?;
    host.0
        .validate_transform_invocation(endpoint, &params)
        .map_err(super::first::adapter_error_to_executor)?;
    Ok(())
}

pub fn read_source(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
) -> Result<(polars::prelude::DataFrame, ProviderReceipt), ExecError> {
    read_source_detailed(endpoint, host).map_err(|failure| failure.error)
}

pub fn read_source_with_projection(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
    projected_columns: Option<Vec<String>>,
) -> Result<(polars::prelude::DataFrame, ProviderReceipt), ExecError> {
    read_source_detailed_with_projection(endpoint, host, projected_columns)
        .map_err(|failure| failure.error)
}

pub(crate) fn read_source_detailed(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
) -> Result<(polars::prelude::DataFrame, ProviderReceipt), super::first::ProviderSourceError> {
    read_source_detailed_with_projection(endpoint, host, None)
}

pub(crate) fn read_pipeline_source_detailed(
    pipeline: &crate::schema::Pipeline,
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
    options: &crate::executor::ExecutionOptions,
) -> Result<(polars::prelude::DataFrame, ProviderReceipt), super::first::ProviderSourceError> {
    debug_assert_ne!(endpoint.provider().len(), 0);
    debug_assert_ne!(endpoint.endpoint().len(), 0);
    let projection = if super::projection::options_allow_column_skipping(options) {
        crate::provider_boundary::resolve_pipeline_source(
            &*host.0,
            crate::provider_boundary::ProviderEndpointInvocation::new(
                endpoint.provider(),
                endpoint.endpoint(),
                "io.source",
            ),
        )
        .and_then(|resolved| {
            super::projection::infer_source_columns(pipeline, &resolved.endpoint.table_schema)
        })
    } else {
        None
    };
    let requested = projection.as_ref().map(|p| p.requested_columns.clone());
    let (frame, receipt) = read_source_detailed_with_projection(endpoint, host, requested)?;
    let frame = match projection {
        Some(plan) => {
            super::projection::restore_skipped_source_columns(frame, &plan.declared_columns)?
        }
        None => frame,
    };
    Ok((frame, receipt))
}

pub(crate) fn read_source_detailed_with_projection(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
    projected_columns: Option<Vec<String>>,
) -> Result<(polars::prelude::DataFrame, ProviderReceipt), super::first::ProviderSourceError> {
    debug_assert_ne!(endpoint.provider().len(), 0);
    debug_assert_ne!(endpoint.endpoint().len(), 0);
    let policy = host.0.endpoint_policy_for_provider(endpoint.provider());
    let mut resolved = crate::provider_boundary::resolve_pipeline_source(
        &*host.0,
        crate::provider_boundary::ProviderEndpointInvocation::new(
            endpoint.provider(),
            endpoint.endpoint(),
            "io.source",
        ),
    )
    .ok_or_else(|| ExecError::Configuration("unregistered source endpoint".into()))?;
    resolved.invocation =
        super::first::invocation(endpoint, &resolved.endpoint, &policy, "io.source")?;
    host.0
        .validate_source_invocation(endpoint, &resolved.invocation.params)
        .map_err(super::first::adapter_error_to_executor)?;
    let params_hash = super::first::endpoint_params_hash(&resolved.invocation.params)?;
    if let Some(stream_host) = host.0.stream_host() {
        return super::stream::read_source_batches(
            stream_host,
            super::stream::SourceBatchParams {
                resolved,
                policy,
                endpoint,
                params_hash: &params_hash,
                projected_columns,
            },
        );
    }
    let response = crate::provider_boundary::dispatch_pipeline_source(
        &*host.0,
        crate::provider_boundary::PipelineSourceDispatch {
            source: resolved,
            policy: policy.clone(),
        },
    )
    .map_err(|error| ExecError::BoundaryViolation(error.to_string()))?;
    super::first::ensure_receipt_identity(
        &response.receipt,
        endpoint,
        seaglass_registry_model::ExecutionMode::SourceRead,
        &params_hash,
    )?;
    if response.receipt.status != seaglass_registry_model::ExecutionReceiptStatus::Succeeded {
        return Err(super::first::ProviderSourceError {
            error: ExecError::BoundaryViolation(
                "provider returned an unsuccessful endpoint receipt".into(),
            ),
            receipt: Some(Box::new(response.receipt)),
        });
    }
    if response.receipt.output_data_hash.as_deref() != Some(response.output.data_hash.as_str()) {
        return Err(ExecError::BoundaryViolation(
            "provider source receipt does not describe returned bytes".into(),
        )
        .into());
    }
    let frame = super::third::decode_provider_dataframe(
        &response.output,
        &response.output_schema,
        policy.limits,
        "source",
    )?;
    Ok((frame, response.receipt))
}
