//! Multi-batch `InvokeSourceNext` draining and rolling BLAKE3 Merkle verification.

pub(super) struct ChunkedSourceState<'a> {
    pub(super) provider: &'a str,
    pub(super) endpoint: &'a str,
    pub(super) effective_limits: seaglass_registry_model::AbiLimits,
    pub(super) first_schema: seaglass_registry_model::TableSchema,
    pub(super) rolling_hash: String,
    pub(super) total_rows: u64,
}

struct BatchFrameInput {
    batch_index: u64,
    child_pid: Option<u32>,
    parts: super::decode::SourceResponseParts,
}

pub(super) fn drain_source_batches(
    host: &super::super::single::ProcessPortHost,
    session: &mut super::super::channel::PersistentProcessPort,
    mut ctx: ChunkedSourceState<'_>,
    on_batch: &mut dyn FnMut(
        seaglass_registry_model::SourceBatch,
    ) -> Result<(), seaglass_registry_model::ProviderDispatchError>,
) -> Result<
    seaglass_registry_model::SourceStreamSummary,
    seaglass_registry_model::ProviderDispatchError,
> {
    debug_assert!(super::MAX_STREAM_BATCHES > 1);
    let child_pid = session.child_pid();
    for batch_index in 1..super::MAX_STREAM_BATCHES {
        let next_req = seaglass_registry_model::ProcessPortRequest::InvokeSourceNext {
            protocol_version: seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            provider: ctx.provider.to_string(),
            endpoint: ctx.endpoint.to_string(),
            batch_index,
            limits: ctx.effective_limits,
        };
        let response = session
            .call(&next_req, host.timeout)
            .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
        let parts = super::decode::poison_on_err(
            session,
            super::decode::extract_invoke_source_next(response),
        )?;
        let frame = BatchFrameInput {
            batch_index,
            child_pid,
            parts,
        };
        let maybe_summary = super::decode::poison_on_err(
            session,
            process_batch_frame(host, &mut ctx, frame, on_batch),
        )?;
        if let Some(summary) = maybe_summary {
            return Ok(summary);
        }
    }
    session.poison();
    Err(seaglass_registry_model::ProviderDispatchError::provider(
        "chunked invoke_source exceeded maximum batch count without is_final=true",
    ))
}

fn process_batch_frame(
    host: &super::super::single::ProcessPortHost,
    ctx: &mut ChunkedSourceState<'_>,
    frame: BatchFrameInput,
    on_batch: &mut dyn FnMut(
        seaglass_registry_model::SourceBatch,
    ) -> Result<(), seaglass_registry_model::ProviderDispatchError>,
) -> Result<
    Option<seaglass_registry_model::SourceStreamSummary>,
    seaglass_registry_model::ProviderDispatchError,
> {
    debug_assert!(frame.batch_index >= 1);
    debug_assert!(!ctx.rolling_hash.is_empty());
    let (output, output_schema, receipt) = frame.parts;
    let is_final = match (output.batch_index, output.is_final) {
        (Some(idx), Some(final_flag)) if idx == frame.batch_index => final_flag,
        _ => {
            return Err(seaglass_registry_model::ProviderDispatchError::provider(
                "invoke_source_next returned mismatched batch_index or omitted is_final",
            ));
        }
    };
    if output_schema != ctx.first_schema {
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            "invoke_source_next output_schema drifted mid-stream",
        ));
    }
    let data_plane = host.decode_inbound_payload(
        output,
        ctx.effective_limits,
        "invoke_source_next",
        frame.child_pid,
    )?;
    super::decode::ensure_succeeded_bytes(&receipt, &data_plane, "invoke_source_next")?;
    super::decode::validate_receipt_provenance(&receipt, ctx.effective_limits)?;
    ctx.rolling_hash = seaglass_registry_model::stream_rolling_blake3_step(
        Some(&ctx.rolling_hash),
        frame.batch_index,
        &data_plane.data_hash,
    );
    if receipt.output_data_hash.as_deref() != Some(ctx.rolling_hash.as_str()) {
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            "invoke_source_next rolling BLAKE3 Merkle digest mismatch",
        ));
    }
    ctx.total_rows = ctx
        .total_rows
        .saturating_add(data_plane.row_count.unwrap_or(0));
    if ctx.total_rows > ctx.effective_limits.max_rows {
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            "chunked invoke_source cumulative rows exceed host max_rows",
        ));
    }
    on_batch(seaglass_registry_model::SourceBatch {
        output: data_plane,
        output_schema,
        batch_index: frame.batch_index,
        is_final,
    })?;
    if is_final {
        return Ok(Some(seaglass_registry_model::SourceStreamSummary {
            receipt,
            expected_output_data_hash: ctx.rolling_hash.clone(),
            batch_count: frame.batch_index.saturating_add(1),
            chunked: true,
        }));
    }
    Ok(None)
}
