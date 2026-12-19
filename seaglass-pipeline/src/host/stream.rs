//! Bounded O(batch) streaming source decode and chunked sink encode helpers for `host`.

type EndpointSpec = seaglass_kernel::pipeline::config::ProviderEndpointSpec;
type ExecError = crate::executor::ExecutorError;
type ProviderReceipt = seaglass_registry_model::ExecutionReceipt;
type SinkPlan = crate::executor::planner::ExecutionSinkPlan;

pub(crate) const DEFAULT_SINK_BATCH_ROWS: usize = 16_384;

pub(crate) struct SourceBatchParams<'a> {
    pub(crate) resolved: crate::provider_boundary::ResolvedProviderSource,
    pub(crate) policy: seaglass_registry_model::ProviderEndpointPolicy,
    pub(crate) endpoint: &'a EndpointSpec,
    pub(crate) params_hash: &'a blake3::Hash,
    pub(crate) projected_columns: Option<Vec<String>>,
}

pub(crate) struct SinkBatchParams<'a> {
    pub(crate) endpoint: &'a EndpointSpec,
    pub(crate) plan: &'a SinkPlan,
    pub(crate) resolved: crate::provider_boundary::ResolvedProviderSink,
    pub(crate) policy: seaglass_registry_model::ProviderEndpointPolicy,
    pub(crate) params_hash: &'a blake3::Hash,
    pub(crate) wire_format: seaglass_registry_model::DataPlaneFormat,
    pub(crate) max_bytes: usize,
    pub(crate) batch_rows: usize,
}

pub(crate) fn read_source_batches(
    stream_host: &dyn seaglass_registry_model::ProviderEndpointStreamHost,
    params: SourceBatchParams<'_>,
) -> Result<(polars::prelude::DataFrame, ProviderReceipt), super::first::ProviderSourceError> {
    debug_assert!(!params.endpoint.provider().is_empty());
    debug_assert!(!params.endpoint.endpoint().is_empty());
    let limits = params.policy.limits;
    let stream_req = seaglass_registry_model::SourceStreamRequest {
        request: seaglass_registry_model::SourceRequest {
            provider: params.resolved.invocation.provider,
            endpoint: params.resolved.invocation.endpoint,
            params: params.resolved.invocation.params,
            limits,
            allowed_capabilities: params.policy.allowed_capabilities,
        },
        projected_columns: params.projected_columns,
    };
    let mut accumulated: Option<polars::prelude::DataFrame> = None;
    let mut decode_failure: Option<ExecError> = None;
    let summary = stream_host
        .source_stream(stream_req, &mut |batch| match decode_and_accumulate_batch(
            &mut accumulated,
            &batch,
            limits,
        ) {
            Ok(()) => Ok(()),
            Err(error) => {
                let message = error.to_string();
                decode_failure = Some(error);
                Err(seaglass_registry_model::ProviderDispatchError::provider(
                    message,
                ))
            }
        })
        .map_err(|error| {
            decode_failure
                .take()
                .unwrap_or_else(|| ExecError::BoundaryViolation(error.to_string()))
        })?;
    super::first::ensure_receipt_identity(
        &summary.receipt,
        params.endpoint,
        seaglass_registry_model::ExecutionMode::SourceRead,
        params.params_hash,
    )?;
    if summary.receipt.status != seaglass_registry_model::ExecutionReceiptStatus::Succeeded {
        return Err(super::first::ProviderSourceError {
            error: ExecError::BoundaryViolation(
                "provider returned an unsuccessful endpoint receipt".into(),
            ),
            receipt: Some(Box::new(summary.receipt)),
        });
    }
    if summary.receipt.output_data_hash.as_deref()
        != Some(summary.expected_output_data_hash.as_str())
    {
        return Err(ExecError::BoundaryViolation(
            "provider source receipt does not describe returned bytes".into(),
        )
        .into());
    }
    let frame = accumulated.ok_or_else(|| {
        ExecError::BoundaryViolation("provider source stream returned zero batches".into())
    })?;
    Ok((frame, summary.receipt))
}

fn decode_and_accumulate_batch(
    accumulated: &mut Option<polars::prelude::DataFrame>,
    batch: &seaglass_registry_model::SourceBatch,
    limits: seaglass_registry_model::AbiLimits,
) -> Result<(), ExecError> {
    debug_assert!(limits.max_payload_bytes > 0);
    debug_assert!(!batch.output.data_hash.is_empty());
    let batch_frame = super::third::decode_provider_dataframe(
        &batch.output,
        &batch.output_schema,
        limits,
        "source",
    )?;
    match accumulated {
        None => {
            *accumulated = Some(batch_frame);
        }
        Some(acc) => {
            acc.vstack_mut(&batch_frame).map_err(|error| {
                ExecError::BoundaryViolation(format!(
                    "provider source stream batch schema mismatch: {error}"
                ))
            })?;
            let total_rows = super::second::usize_to_u64(acc.height())?;
            let total_bytes = super::second::usize_to_u64(acc.estimated_size())?;
            if total_rows > limits.max_rows || total_bytes > limits.max_payload_bytes {
                return Err(ExecError::BoundaryViolation(
                    "provider source stream cumulative rows or bytes exceed host policy".into(),
                ));
            }
        }
    }
    Ok(())
}

pub(crate) fn write_sink_batches(
    stream_host: &dyn seaglass_registry_model::ProviderEndpointStreamHost,
    output: &polars::prelude::DataFrame,
    params: SinkBatchParams<'_>,
) -> Result<ProviderReceipt, super::first::ProviderSinkError> {
    debug_assert!(params.batch_rows > 0);
    debug_assert!(!params.endpoint.provider().is_empty());
    let total_rows = output.height();
    let limits = params.policy.limits;
    let wire_format = params.wire_format;
    let max_bytes = params.max_bytes;
    let batch_rows = params.batch_rows.max(1);
    let stream_req = seaglass_registry_model::SinkStreamRequest {
        provider: params.resolved.invocation.provider,
        endpoint: params.resolved.invocation.endpoint,
        params: params.resolved.invocation.params,
        limits,
        allowed_capabilities: params.policy.allowed_capabilities,
    };
    let mut encode_failure: Option<ExecError> = None;
    let summary = stream_host
        .sink_stream(stream_req, &mut |batch_index| {
            encode_next_sink_slice(
                output,
                total_rows,
                SinkSliceSpec {
                    batch_index,
                    batch_rows,
                    wire_format,
                    max_bytes,
                    limits,
                },
                &mut encode_failure,
            )
        })
        .map_err(|error| {
            encode_failure
                .take()
                .unwrap_or_else(|| ExecError::BoundaryViolation(error.to_string()))
        })?;
    super::seventh::verify_sink_receipt(
        summary.receipt,
        params.endpoint,
        params.plan,
        params.params_hash,
        &summary.expected_input_data_hash,
    )
}

struct SinkSliceSpec {
    batch_index: u64,
    batch_rows: usize,
    wire_format: seaglass_registry_model::DataPlaneFormat,
    max_bytes: usize,
    limits: seaglass_registry_model::AbiLimits,
}

fn encode_next_sink_slice(
    output: &polars::prelude::DataFrame,
    total_rows: usize,
    spec: SinkSliceSpec,
    encode_failure: &mut Option<ExecError>,
) -> Result<
    Option<(seaglass_registry_model::DataPlanePayload, bool)>,
    seaglass_registry_model::ProviderDispatchError,
> {
    debug_assert!(spec.batch_rows > 0);
    debug_assert!(spec.limits.max_payload_bytes > 0);
    let Ok(idx_usize) = usize::try_from(spec.batch_index) else {
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            "sink batch_index exceeds platform addressable bound",
        ));
    };
    let start = idx_usize.saturating_mul(spec.batch_rows);
    if total_rows == 0 {
        if spec.batch_index > 0 {
            return Ok(None);
        }
        let payload = encode_slice_checked(output, &spec, encode_failure)?;
        return Ok(Some((payload, true)));
    }
    if start >= total_rows {
        return Ok(None);
    }
    let remaining = total_rows.saturating_sub(start);
    let chunk_len = remaining.min(spec.batch_rows);
    let is_final = start.saturating_add(chunk_len) >= total_rows;
    let Ok(offset_i64) = i64::try_from(start) else {
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            "sink batch offset exceeds i64 bound",
        ));
    };
    let slice = output.slice(offset_i64, chunk_len);
    let payload = encode_slice_checked(&slice, &spec, encode_failure)?;
    Ok(Some((payload, is_final)))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "encodes Polars DataFrame bytes and formats ExecutorError at runtime"
    )
)]
fn encode_slice_checked(
    slice: &polars::prelude::DataFrame,
    spec: &SinkSliceSpec,
    encode_failure: &mut Option<ExecError>,
) -> Result<seaglass_registry_model::DataPlanePayload, seaglass_registry_model::ProviderDispatchError>
{
    match super::second::encode_provider_dataframe(
        slice,
        spec.wire_format,
        spec.max_bytes,
        spec.limits,
    ) {
        Ok(encoded) => Ok(encoded),
        Err(error) => {
            let message = error.to_string();
            *encode_failure = Some(error);
            Err(seaglass_registry_model::ProviderDispatchError::provider(
                message,
            ))
        }
    }
}
