//! Wire response extraction and stream-error helpers for chunked process-port RPCs.

pub(super) type SourceResponseParts = (
    seaglass_registry_model::ProcessPortPayload,
    seaglass_registry_model::TableSchema,
    seaglass_registry_model::ExecutionReceipt,
);

pub(super) type SinkBatchResponseParts = (
    u64,
    bool,
    String,
    Option<seaglass_registry_model::ExecutionReceipt>,
);

pub(super) struct TransformBatchResponseParts {
    pub(super) batch_index: u64,
    pub(super) is_final: bool,
    pub(super) rolling_input_data_hash: String,
    pub(super) rolling_output_data_hash: String,
    pub(super) output: seaglass_registry_model::ProcessPortPayload,
    pub(super) output_schema: seaglass_registry_model::TableSchema,
    pub(super) receipt: Option<seaglass_registry_model::ExecutionReceipt>,
}

pub(super) fn validate_receipt_provenance(
    receipt: &seaglass_registry_model::ExecutionReceipt,
    effective_limits: seaglass_registry_model::AbiLimits,
) -> Result<(), seaglass_registry_model::ProviderDispatchError> {
    debug_assert!(effective_limits.max_name_bytes > 0);
    seaglass_registry_model::validate_provenance_edges(&receipt.provenance_edges, effective_limits)
        .map_err(|error| seaglass_registry_model::ProviderDispatchError::provider(error.message))
}

pub(super) fn poison_on_err<T>(
    session: &mut super::super::channel::PersistentProcessPort,
    result: Result<T, seaglass_registry_model::ProviderDispatchError>,
) -> Result<T, seaglass_registry_model::ProviderDispatchError> {
    if result.is_err() {
        session.poison();
    }
    result
}

pub(super) fn ensure_succeeded_bytes(
    receipt: &seaglass_registry_model::ExecutionReceipt,
    data_plane: &seaglass_registry_model::DataPlanePayload,
    op_name: &str,
) -> Result<(), seaglass_registry_model::ProviderDispatchError> {
    debug_assert!(!op_name.is_empty());
    if receipt.status == seaglass_registry_model::ExecutionReceiptStatus::Succeeded
        && data_plane.bytes.is_none()
    {
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            format!("process-port {op_name} succeeded without data-plane payload bytes"),
        ));
    }
    Ok(())
}

pub(super) fn extract_invoke_source(
    response: seaglass_registry_model::ProcessPortResponse,
) -> Result<SourceResponseParts, seaglass_registry_model::ProviderDispatchError> {
    match response {
        seaglass_registry_model::ProcessPortResponse::InvokeSource {
            output,
            output_schema,
            receipt,
            ..
        } => Ok((output, output_schema, receipt)),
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

pub(super) fn extract_invoke_source_next(
    response: seaglass_registry_model::ProcessPortResponse,
) -> Result<SourceResponseParts, seaglass_registry_model::ProviderDispatchError> {
    match response {
        seaglass_registry_model::ProcessPortResponse::InvokeSourceNext {
            output,
            output_schema,
            receipt,
            ..
        } => Ok((output, output_schema, receipt)),
        seaglass_registry_model::ProcessPortResponse::Error { message, .. } => Err(
            seaglass_registry_model::ProviderDispatchError::provider(message),
        ),
        seaglass_registry_model::ProcessPortResponse::Manifest { .. }
        | seaglass_registry_model::ProcessPortResponse::PlanSink { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSink { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSinkBatch { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSource { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeTransform { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeTransformBatch { .. } => {
            Err(seaglass_registry_model::ProviderDispatchError::provider(
                "process-port returned unexpected response to invoke_source_next",
            ))
        }
    }
}

pub(super) fn extract_invoke_sink_batch(
    response: seaglass_registry_model::ProcessPortResponse,
) -> Result<SinkBatchResponseParts, seaglass_registry_model::ProviderDispatchError> {
    match response {
        seaglass_registry_model::ProcessPortResponse::InvokeSinkBatch {
            batch_index,
            is_final,
            rolling_data_hash,
            receipt,
            ..
        } => Ok((batch_index, is_final, rolling_data_hash, receipt)),
        seaglass_registry_model::ProcessPortResponse::Error { message, .. } => Err(
            seaglass_registry_model::ProviderDispatchError::provider(message),
        ),
        seaglass_registry_model::ProcessPortResponse::Manifest { .. }
        | seaglass_registry_model::ProcessPortResponse::PlanSink { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSink { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSource { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSourceNext { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeTransform { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeTransformBatch { .. } => {
            Err(seaglass_registry_model::ProviderDispatchError::provider(
                "process-port returned unexpected response to invoke_sink_batch",
            ))
        }
    }
}

pub(super) fn extract_invoke_transform_batch(
    response: seaglass_registry_model::ProcessPortResponse,
) -> Result<TransformBatchResponseParts, seaglass_registry_model::ProviderDispatchError> {
    match response {
        seaglass_registry_model::ProcessPortResponse::InvokeTransformBatch {
            batch_index,
            is_final,
            rolling_input_data_hash,
            rolling_output_data_hash,
            output,
            output_schema,
            receipt,
            ..
        } => Ok(TransformBatchResponseParts {
            batch_index,
            is_final,
            rolling_input_data_hash,
            rolling_output_data_hash,
            output,
            output_schema,
            receipt,
        }),
        seaglass_registry_model::ProcessPortResponse::Error { message, .. } => Err(
            seaglass_registry_model::ProviderDispatchError::provider(message),
        ),
        seaglass_registry_model::ProcessPortResponse::Manifest { .. }
        | seaglass_registry_model::ProcessPortResponse::PlanSink { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSink { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSinkBatch { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSource { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSourceNext { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeTransform { .. } => {
            Err(seaglass_registry_model::ProviderDispatchError::provider(
                "process-port returned unexpected response to invoke_transform_batch",
            ))
        }
    }
}
