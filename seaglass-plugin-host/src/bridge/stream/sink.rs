//! Chunked sink streaming (`InvokeSinkBatch`) with rolling BLAKE3 Merkle verification.

struct BatchStep<'a> {
    request: &'a seaglass_registry_model::SinkStreamRequest,
    effective_limits: seaglass_registry_model::AbiLimits,
    batch_index: u64,
    is_final: bool,
    payload: seaglass_registry_model::DataPlanePayload,
}

pub(super) fn execute_chunked(
    host: &super::super::single::ProcessPortHost,
    request: &seaglass_registry_model::SinkStreamRequest,
    effective_limits: seaglass_registry_model::AbiLimits,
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
    debug_assert!(!request.provider.is_empty());
    debug_assert!(!request.endpoint.is_empty());
    let mut guard = host.session.lock().map_err(|_| {
        seaglass_registry_model::ProviderDispatchError::provider(
            "persistent process-port session mutex poisoned",
        )
    })?;
    if guard.circuit_open {
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            "process-port circuit breaker is open after repeated failures",
        ));
    }
    let session = guard.session.as_mut().ok_or_else(|| {
        seaglass_registry_model::ProviderDispatchError::provider(
            "persistent process-port session is no longer active",
        )
    })?;
    let outcome = run_persistent_batches(host, session, request, effective_limits, next_batch);
    if outcome.is_err() && session.is_poisoned() {
        guard.session = None;
    }
    debug_assert!(outcome.is_ok() || guard.session.is_none());
    outcome
}

fn run_persistent_batches(
    host: &super::super::single::ProcessPortHost,
    session: &mut super::super::channel::PersistentProcessPort,
    request: &seaglass_registry_model::SinkStreamRequest,
    effective_limits: seaglass_registry_model::AbiLimits,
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
    debug_assert!(super::MAX_STREAM_BATCHES > 0);
    let mut rolling_hash: Option<String> = None;
    let mut total_rows: u64 = 0;
    for batch_index in 0..super::MAX_STREAM_BATCHES {
        let Some((payload, is_final)) = next_batch(batch_index)? else {
            session.poison();
            return Err(seaglass_registry_model::ProviderDispatchError::provider(
                "chunked invoke_sink_batch ended before an is_final=true batch",
            ));
        };
        total_rows = total_rows.saturating_add(payload.row_count.unwrap_or(0));
        if total_rows > effective_limits.max_rows {
            session.poison();
            return Err(seaglass_registry_model::ProviderDispatchError::provider(
                "chunked invoke_sink_batch cumulative rows exceed host max_rows",
            ));
        }
        let step = BatchStep {
            request,
            effective_limits,
            batch_index,
            is_final,
            payload,
        };
        let maybe_summary = send_batch(host, session, step, &mut rolling_hash)?;
        if let Some(summary) = maybe_summary {
            return Ok(summary);
        }
    }
    session.poison();
    Err(seaglass_registry_model::ProviderDispatchError::provider(
        "chunked invoke_sink_batch exceeded maximum batch count without is_final=true",
    ))
}

fn send_batch(
    host: &super::super::single::ProcessPortHost,
    session: &mut super::super::channel::PersistentProcessPort,
    step: BatchStep<'_>,
    rolling_hash: &mut Option<String>,
) -> Result<
    Option<seaglass_registry_model::SinkStreamSummary>,
    seaglass_registry_model::ProviderDispatchError,
> {
    debug_assert!(!step.request.provider.is_empty());
    debug_assert!(step.effective_limits.max_payload_bytes > 0);
    let (mut wire_payload, _handoff_guard) = super::decode::poison_on_err(
        session,
        host.prepare_outbound_payload(&step.payload, step.effective_limits),
    )?;
    wire_payload.batch_index = Some(step.batch_index);
    wire_payload.is_final = Some(step.is_final);
    let next_rolling = seaglass_registry_model::stream_rolling_blake3_step(
        rolling_hash.as_deref(),
        step.batch_index,
        &wire_payload.data_hash,
    );
    let wire_request = seaglass_registry_model::ProcessPortRequest::InvokeSinkBatch {
        protocol_version: seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION.to_string(),
        provider: step.request.provider.clone(),
        endpoint: step.request.endpoint.clone(),
        params: step.request.params.clone(),
        input: wire_payload,
        limits: step.effective_limits,
        allowed_capabilities: step.request.allowed_capabilities.clone(),
    };
    let response = session
        .call(&wire_request, host.timeout)
        .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
    let (resp_idx, resp_final, resp_rolling, receipt) =
        super::decode::poison_on_err(session, super::decode::extract_invoke_sink_batch(response))?;
    if resp_idx != step.batch_index || resp_final != step.is_final || resp_rolling != next_rolling {
        session.poison();
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            "invoke_sink_batch returned mismatched batch_index, is_final, or rolling digest",
        ));
    }
    *rolling_hash = Some(next_rolling.clone());
    if step.is_final {
        let Some(final_receipt) = receipt else {
            session.poison();
            return Err(seaglass_registry_model::ProviderDispatchError::provider(
                "invoke_sink_batch final batch omitted execution receipt",
            ));
        };
        super::decode::poison_on_err(
            session,
            super::decode::validate_receipt_provenance(&final_receipt, step.effective_limits),
        )?;
        return Ok(Some(seaglass_registry_model::SinkStreamSummary {
            receipt: final_receipt,
            expected_input_data_hash: next_rolling,
            batch_count: step.batch_index.saturating_add(1),
        }));
    }
    Ok(None)
}
