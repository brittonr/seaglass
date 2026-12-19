//! Source chunked streaming entry point and batch-0 verification for `ProcessPortHost`.

pub(super) struct InitialDispatch<'a> {
    pub(super) wire_request: &'a seaglass_registry_model::ProcessPortRequest,
    pub(super) provider: &'a str,
    pub(super) endpoint: &'a str,
    pub(super) effective_limits: seaglass_registry_model::AbiLimits,
}

pub(super) fn execute_batches(
    host: &super::super::single::ProcessPortHost,
    dispatch: InitialDispatch<'_>,
    on_batch: &mut dyn FnMut(
        seaglass_registry_model::SourceBatch,
    ) -> Result<(), seaglass_registry_model::ProviderDispatchError>,
) -> Result<
    seaglass_registry_model::SourceStreamSummary,
    seaglass_registry_model::ProviderDispatchError,
> {
    debug_assert!(!dispatch.provider.is_empty());
    debug_assert!(!dispatch.endpoint.is_empty());
    match host.session_mode {
        seaglass_registry_model::ProcessPortSessionMode::SingleShot => {
            let response = host
                .call(dispatch.wire_request)
                .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
            finish_single_shot(host, response, dispatch.effective_limits, on_batch)
        }
        seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson => {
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
            let outcome = run_persistent(host, session, dispatch, on_batch);
            if outcome.is_err() && session.is_poisoned() {
                guard.session = None;
            }
            debug_assert!(outcome.is_ok() || guard.session.is_none());
            outcome
        }
    }
}

fn finish_single_shot(
    host: &super::super::single::ProcessPortHost,
    response: seaglass_registry_model::ProcessPortResponse,
    effective_limits: seaglass_registry_model::AbiLimits,
    on_batch: &mut dyn FnMut(
        seaglass_registry_model::SourceBatch,
    ) -> Result<(), seaglass_registry_model::ProviderDispatchError>,
) -> Result<
    seaglass_registry_model::SourceStreamSummary,
    seaglass_registry_model::ProviderDispatchError,
> {
    let (output, output_schema, receipt) = super::decode::extract_invoke_source(response)?;
    if output.is_final == Some(false) {
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            "chunked source streaming requires persistent_ndjson session_mode",
        ));
    }
    emit_single_batch(
        host,
        (output, output_schema, receipt),
        effective_limits,
        None,
        on_batch,
    )
}

fn run_persistent(
    host: &super::super::single::ProcessPortHost,
    session: &mut super::super::channel::PersistentProcessPort,
    dispatch: InitialDispatch<'_>,
    on_batch: &mut dyn FnMut(
        seaglass_registry_model::SourceBatch,
    ) -> Result<(), seaglass_registry_model::ProviderDispatchError>,
) -> Result<
    seaglass_registry_model::SourceStreamSummary,
    seaglass_registry_model::ProviderDispatchError,
> {
    debug_assert!(!dispatch.provider.is_empty());
    debug_assert!(dispatch.effective_limits.max_payload_bytes > 0);
    let response = session
        .call(dispatch.wire_request, host.timeout)
        .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
    let (output, output_schema, receipt) = super::decode::extract_invoke_source(response)?;
    super::super::policy::validate_source_output_schema(&output_schema)
        .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
    let child_pid = session.child_pid();
    if output.is_final.unwrap_or(true) {
        return super::decode::poison_on_err(
            session,
            emit_single_batch(
                host,
                (output, output_schema, receipt),
                dispatch.effective_limits,
                child_pid,
                on_batch,
            ),
        );
    }
    let ctx = super::decode::poison_on_err(
        session,
        begin_chunked(
            host,
            (output, output_schema, receipt),
            dispatch,
            child_pid,
            on_batch,
        ),
    )?;
    super::next::drain_source_batches(host, session, ctx, on_batch)
}

fn emit_single_batch(
    host: &super::super::single::ProcessPortHost,
    parts: super::decode::SourceResponseParts,
    effective_limits: seaglass_registry_model::AbiLimits,
    child_pid: Option<u32>,
    on_batch: &mut dyn FnMut(
        seaglass_registry_model::SourceBatch,
    ) -> Result<(), seaglass_registry_model::ProviderDispatchError>,
) -> Result<
    seaglass_registry_model::SourceStreamSummary,
    seaglass_registry_model::ProviderDispatchError,
> {
    let (output, output_schema, receipt) = parts;
    if output.batch_index.is_some_and(|idx| idx != 0) {
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            "single-batch invoke_source batch_index must be 0 when set",
        ));
    }
    super::super::policy::validate_source_output_schema(&output_schema)
        .map_err(seaglass_registry_model::ProviderDispatchError::provider)?;
    super::decode::validate_receipt_provenance(&receipt, effective_limits)?;
    let data_plane =
        host.decode_inbound_payload(output, effective_limits, "invoke_source", child_pid)?;
    super::decode::ensure_succeeded_bytes(&receipt, &data_plane, "invoke_source")?;
    let expected_hash = data_plane.data_hash.clone();
    on_batch(seaglass_registry_model::SourceBatch {
        output: data_plane,
        output_schema,
        batch_index: 0,
        is_final: true,
    })?;
    debug_assert!(!expected_hash.is_empty());
    Ok(seaglass_registry_model::SourceStreamSummary {
        receipt,
        expected_output_data_hash: expected_hash,
        batch_count: 1,
        chunked: false,
    })
}

fn begin_chunked<'a>(
    host: &super::super::single::ProcessPortHost,
    parts: super::decode::SourceResponseParts,
    dispatch: InitialDispatch<'a>,
    child_pid: Option<u32>,
    on_batch: &mut dyn FnMut(
        seaglass_registry_model::SourceBatch,
    ) -> Result<(), seaglass_registry_model::ProviderDispatchError>,
) -> Result<super::next::ChunkedSourceState<'a>, seaglass_registry_model::ProviderDispatchError> {
    let (output, output_schema, receipt) = parts;
    if output.batch_index != Some(0) {
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            "chunked invoke_source first batch must set batch_index=0",
        ));
    }
    let data_plane = host.decode_inbound_payload(
        output,
        dispatch.effective_limits,
        "invoke_source",
        child_pid,
    )?;
    super::decode::ensure_succeeded_bytes(&receipt, &data_plane, "invoke_source")?;
    super::decode::validate_receipt_provenance(&receipt, dispatch.effective_limits)?;
    let rolling_0 =
        seaglass_registry_model::stream_rolling_blake3_step(None, 0, &data_plane.data_hash);
    if receipt.output_data_hash.as_deref() != Some(rolling_0.as_str()) {
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            "chunked invoke_source batch 0 rolling digest mismatch",
        ));
    }
    let batch0_rows = data_plane.row_count.unwrap_or(0);
    if batch0_rows > dispatch.effective_limits.max_rows {
        return Err(seaglass_registry_model::ProviderDispatchError::provider(
            "chunked invoke_source rows exceed host max_rows",
        ));
    }
    on_batch(seaglass_registry_model::SourceBatch {
        output: data_plane,
        output_schema: output_schema.clone(),
        batch_index: 0,
        is_final: false,
    })?;
    debug_assert!(!rolling_0.is_empty());
    Ok(super::next::ChunkedSourceState {
        provider: dispatch.provider,
        endpoint: dispatch.endpoint,
        effective_limits: dispatch.effective_limits,
        first_schema: output_schema,
        rolling_hash: rolling_0,
        total_rows: batch0_rows,
    })
}
