/// Apply a mid-pipeline provider transform (`InvokeTransform`), returning the output table and receipt.
pub fn apply_transform(
    endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
    host: &seaglass_registry_model::ProviderHostCapability,
    input: &polars::prelude::DataFrame,
    node_id: &str,
) -> Result<
    (
        polars::prelude::DataFrame,
        seaglass_registry_model::ExecutionReceipt,
    ),
    crate::executor::ExecutorError,
> {
    apply_transform_detailed(endpoint, host, input, node_id).map_err(|failure| failure.error)
}

/// Apply a mid-pipeline provider transform in bounded `batch_rows` chunks over `InvokeTransformBatch`
/// when supported, falling back to single-batch `InvokeTransform` otherwise.
pub fn apply_transform_chunked(
    endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
    host: &seaglass_registry_model::ProviderHostCapability,
    input: &polars::prelude::DataFrame,
    node_id: &str,
    batch_rows: u64,
) -> Result<
    (
        polars::prelude::DataFrame,
        seaglass_registry_model::ExecutionReceipt,
    ),
    crate::executor::ExecutorError,
> {
    let rows = usize::try_from(batch_rows.max(1)).map_err(|_| {
        crate::executor::ExecutorError::BoundaryViolation(
            "provider transform batch_rows exceeds platform addressable bound".into(),
        )
    })?;
    apply_transform_detailed_with_batch(endpoint, host, input, node_id, Some(rows))
        .map_err(|failure| failure.error)
}

pub(crate) fn apply_transform_detailed(
    endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
    host: &seaglass_registry_model::ProviderHostCapability,
    input: &polars::prelude::DataFrame,
    node_id: &str,
) -> Result<
    (
        polars::prelude::DataFrame,
        seaglass_registry_model::ExecutionReceipt,
    ),
    super::first::ProviderTransformError,
> {
    apply_transform_detailed_with_batch(endpoint, host, input, node_id, None)
}

pub(crate) fn apply_transform_detailed_with_batch(
    endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
    host: &seaglass_registry_model::ProviderHostCapability,
    input: &polars::prelude::DataFrame,
    node_id: &str,
    forced_batch_rows: Option<usize>,
) -> Result<
    (
        polars::prelude::DataFrame,
        seaglass_registry_model::ExecutionReceipt,
    ),
    super::first::ProviderTransformError,
> {
    debug_assert!(!endpoint.provider().is_empty());
    debug_assert!(!node_id.is_empty());
    let policy = host.0.endpoint_policy_for_provider(endpoint.provider());
    let mut resolved = crate::provider_boundary::resolve_pipeline_transform_endpoint(
        &*host.0,
        crate::provider_boundary::ProviderEndpointInvocation::new(
            endpoint.provider(),
            endpoint.endpoint(),
            node_id,
        ),
    )
    .ok_or_else(|| {
        crate::executor::ExecutorError::Configuration("unregistered transform endpoint".into())
    })?;
    resolved.invocation = super::first::invocation(endpoint, &resolved.endpoint, &policy, node_id)?;
    host.0
        .validate_transform_invocation(endpoint, &resolved.invocation.params)
        .map_err(super::first::adapter_error_to_executor)?;
    if super::second::usize_to_u64(input.height())? > policy.limits.max_rows {
        return Err(crate::executor::ExecutorError::BoundaryViolation(
            "provider transform input exceeds host max_rows".into(),
        )
        .into());
    }
    let actual_schema = super::second::dataframe_to_table_schema(input);
    seaglass_registry_model::validate_table_schema_matches(
        &resolved.endpoint.table_schema,
        &actual_schema,
    )
    .map_err(|error| crate::executor::ExecutorError::BoundaryViolation(error.message))?;
    let params_hash = super::first::endpoint_params_hash(&resolved.invocation.params)?;
    let wire_format = host.0.preferred_data_plane_format(endpoint.provider());
    let max_bytes = usize::try_from(policy.limits.max_payload_bytes).map_err(|_| {
        crate::executor::ExecutorError::BoundaryViolation(
            "provider transform max_payload_bytes exceeds platform addressable bound".into(),
        )
    })?;
    let batch_params = super::transformstream::TransformBatchParams {
        endpoint,
        resolved,
        policy,
        params_hash: &params_hash,
        wire_format,
        max_bytes,
        batch_rows: forced_batch_rows
            .unwrap_or(super::transformstream::DEFAULT_TRANSFORM_BATCH_ROWS)
            .max(1),
    };
    dispatch_transform_with_mode(host, input, batch_params, forced_batch_rows.is_some())
}

fn dispatch_transform_with_mode(
    host: &seaglass_registry_model::ProviderHostCapability,
    input: &polars::prelude::DataFrame,
    params: super::transformstream::TransformBatchParams<'_>,
    has_forced_batch: bool,
) -> Result<
    (
        polars::prelude::DataFrame,
        seaglass_registry_model::ExecutionReceipt,
    ),
    super::first::ProviderTransformError,
> {
    debug_assert!(params.batch_rows > 0);
    debug_assert!(params.max_bytes > 0);
    if let Some(stream_host) = host.0.stream_host() {
        let is_chunked_mode = stream_host.supports_chunked_streaming(params.endpoint.provider())
            && (has_forced_batch
                || input.height() > super::transformstream::DEFAULT_TRANSFORM_BATCH_ROWS);
        if is_chunked_mode {
            return super::transformstream::apply_transform_batches(stream_host, input, params);
        }
    }
    let payload = super::second::encode_provider_dataframe(
        input,
        params.wire_format,
        params.max_bytes,
        params.policy.limits,
    )?;
    let input_hash = payload.data_hash.clone();
    let limits = params.policy.limits;
    let response = crate::provider_boundary::dispatch_pipeline_transform(
        &*host.0,
        crate::provider_boundary::PipelineTransformDispatch {
            transform: params.resolved,
            policy: params.policy,
            input: payload,
        },
    )
    .map_err(|error| crate::executor::ExecutorError::BoundaryViolation(error.to_string()))?;
    verify_transform_receipt(&response, params.endpoint, params.params_hash, &input_hash)?;
    let frame = super::third::decode_provider_dataframe(
        &response.output,
        &response.output_schema,
        limits,
        "transform",
    )?;
    Ok((frame, response.receipt))
}

fn verify_transform_receipt(
    response: &seaglass_registry_model::TransformResponse,
    endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
    params_hash: &blake3::Hash,
    input_hash: &str,
) -> Result<(), super::first::ProviderTransformError> {
    debug_assert!(!input_hash.is_empty());
    debug_assert!(!endpoint.endpoint().is_empty());
    super::first::ensure_receipt_identity(
        &response.receipt,
        endpoint,
        seaglass_registry_model::ExecutionMode::TransformExecute,
        params_hash,
    )?;
    if response.receipt.input_data_hash.as_deref() != Some(input_hash) {
        return Err(crate::executor::ExecutorError::BoundaryViolation(
            "provider transform receipt does not bind submitted input bytes".into(),
        )
        .into());
    }
    if response.receipt.status != seaglass_registry_model::ExecutionReceiptStatus::Succeeded {
        return Err(super::first::ProviderTransformError {
            error: crate::executor::ExecutorError::BoundaryViolation(
                "provider returned an unsuccessful endpoint receipt".into(),
            ),
            receipt: Some(Box::new(response.receipt.clone())),
        });
    }
    if response.receipt.output_data_hash.as_deref() != Some(response.output.data_hash.as_str()) {
        return Err(crate::executor::ExecutorError::BoundaryViolation(
            "provider transform receipt does not describe returned bytes".into(),
        )
        .into());
    }
    Ok(())
}
