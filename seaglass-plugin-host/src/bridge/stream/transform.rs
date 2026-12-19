//! Chunked mid-pipeline transform streaming (`InvokeTransformBatch`) with rolling BLAKE3 Merkle
//! input & output verification and schema-stability enforcement.

type DispatchErr = seaglass_registry_model::ProviderDispatchError;
type BatchRequest = seaglass_registry_model::TransformStreamRequest;
type BatchSummary = seaglass_registry_model::TransformStreamSummary;
type NextBatchFn<'a> = &'a mut dyn FnMut(
    u64,
) -> Result<
    Option<(seaglass_registry_model::DataPlanePayload, bool)>,
    DispatchErr,
>;
type OnBatchFn<'a> =
    &'a mut dyn FnMut(seaglass_registry_model::TransformBatch) -> Result<(), DispatchErr>;

struct BatchContext<'a> {
    host: &'a super::super::single::ProcessPortHost,
    request: &'a BatchRequest,
    effective_limits: seaglass_registry_model::AbiLimits,
    child_pid: Option<u32>,
}

struct BatchInput {
    batch_index: u64,
    is_final: bool,
    payload: seaglass_registry_model::DataPlanePayload,
}

struct BatchState {
    rolling_in: Option<String>,
    rolling_out: Option<String>,
    first_schema: Option<seaglass_registry_model::TableSchema>,
    total_input_rows: u64,
    total_output_rows: u64,
}

struct BatchVerification {
    batch_index: u64,
    is_final: bool,
    next_rolling_in: String,
    parts: super::decode::TransformBatchResponseParts,
}

type VerifiedBatchParts = (
    seaglass_registry_model::DataPlanePayload,
    seaglass_registry_model::TableSchema,
    Option<seaglass_registry_model::ExecutionReceipt>,
    String,
);

pub(super) fn execute_chunked(
    host: &super::super::single::ProcessPortHost,
    request: &BatchRequest,
    effective_limits: seaglass_registry_model::AbiLimits,
    next_batch: NextBatchFn<'_>,
    on_batch: OnBatchFn<'_>,
) -> Result<BatchSummary, DispatchErr> {
    debug_assert!(!request.provider.is_empty());
    debug_assert!(!request.endpoint.is_empty());
    let mut guard = host
        .session
        .lock()
        .map_err(|_| DispatchErr::provider("persistent process-port session mutex poisoned"))?;
    if guard.circuit_open {
        return Err(DispatchErr::provider(
            "process-port circuit breaker is open after repeated failures",
        ));
    }
    let session = guard.session.as_mut().ok_or_else(|| {
        DispatchErr::provider("persistent process-port session is no longer active")
    })?;
    let ctx = BatchContext {
        host,
        request,
        effective_limits,
        child_pid: session.child_pid(),
    };
    let outcome = run_persistent_batches(&ctx, session, next_batch, on_batch);
    if outcome.is_err() && session.is_poisoned() {
        guard.session = None;
    }
    debug_assert!(outcome.is_ok() || guard.session.is_none());
    outcome
}

fn run_persistent_batches(
    ctx: &BatchContext<'_>,
    session: &mut super::super::channel::PersistentProcessPort,
    next_batch: NextBatchFn<'_>,
    on_batch: OnBatchFn<'_>,
) -> Result<BatchSummary, DispatchErr> {
    debug_assert!(super::MAX_STREAM_BATCHES > 0);
    debug_assert!(ctx.effective_limits.max_payload_bytes > 0);
    let mut state = BatchState {
        rolling_in: None,
        rolling_out: None,
        first_schema: None,
        total_input_rows: 0,
        total_output_rows: 0,
    };
    for batch_index in 0..super::MAX_STREAM_BATCHES {
        let Some((payload, is_final)) = next_batch(batch_index)? else {
            session.poison();
            return Err(DispatchErr::provider(
                "chunked invoke_transform_batch ended before an is_final=true batch",
            ));
        };
        state.total_input_rows = state
            .total_input_rows
            .saturating_add(payload.row_count.unwrap_or(0));
        if state.total_input_rows > ctx.effective_limits.max_rows {
            session.poison();
            return Err(DispatchErr::provider(
                "chunked invoke_transform_batch cumulative input rows exceed host max_rows",
            ));
        }
        let input = BatchInput {
            batch_index,
            is_final,
            payload,
        };
        if let Some(summary) = send_batch(ctx, session, input, &mut state, on_batch)? {
            return Ok(summary);
        }
    }
    session.poison();
    Err(DispatchErr::provider(
        "chunked invoke_transform_batch exceeded maximum batch count without is_final=true",
    ))
}

fn send_batch(
    ctx: &BatchContext<'_>,
    session: &mut super::super::channel::PersistentProcessPort,
    input: BatchInput,
    state: &mut BatchState,
    on_batch: OnBatchFn<'_>,
) -> Result<Option<BatchSummary>, DispatchErr> {
    debug_assert!(!ctx.request.provider.is_empty());
    debug_assert!(ctx.effective_limits.max_payload_bytes > 0);
    let (mut wire_payload, _handoff_guard) = super::decode::poison_on_err(
        session,
        ctx.host
            .prepare_outbound_payload(&input.payload, ctx.effective_limits),
    )?;
    wire_payload.batch_index = Some(input.batch_index);
    wire_payload.is_final = Some(input.is_final);
    let next_rolling_in = seaglass_registry_model::stream_rolling_blake3_step(
        state.rolling_in.as_deref(),
        input.batch_index,
        &wire_payload.data_hash,
    );
    let wire_request = seaglass_registry_model::ProcessPortRequest::InvokeTransformBatch {
        protocol_version: seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION.to_string(),
        provider: ctx.request.provider.clone(),
        endpoint: ctx.request.endpoint.clone(),
        params: ctx.request.params.clone(),
        input: wire_payload,
        limits: ctx.effective_limits,
        allowed_capabilities: ctx.request.allowed_capabilities.clone(),
    };
    let response = session
        .call(&wire_request, ctx.host.timeout)
        .map_err(DispatchErr::provider)?;
    let parts = super::decode::poison_on_err(
        session,
        super::decode::extract_invoke_transform_batch(response),
    )?;
    let check = BatchVerification {
        batch_index: input.batch_index,
        is_final: input.is_final,
        next_rolling_in,
        parts,
    };
    super::decode::poison_on_err(session, verify_and_emit(ctx, check, state, on_batch))
}

fn verify_and_emit(
    ctx: &BatchContext<'_>,
    check: BatchVerification,
    state: &mut BatchState,
    on_batch: OnBatchFn<'_>,
) -> Result<Option<BatchSummary>, DispatchErr> {
    debug_assert!(!check.next_rolling_in.is_empty());
    debug_assert!(ctx.effective_limits.max_payload_bytes > 0);
    let (data_plane, output_schema, receipt, next_rolling_out) =
        verify_batch_headers_and_payload(ctx, &check, state)?;
    state.rolling_in = Some(check.next_rolling_in.clone());
    state.rolling_out = Some(next_rolling_out.clone());
    if check.is_final {
        let Some(final_receipt) = receipt else {
            return Err(DispatchErr::provider(
                "invoke_transform_batch final batch omitted execution receipt",
            ));
        };
        super::decode::ensure_succeeded_bytes(
            &final_receipt,
            &data_plane,
            "invoke_transform_batch",
        )?;
        on_batch(seaglass_registry_model::TransformBatch {
            output: data_plane,
            output_schema,
            batch_index: check.batch_index,
            is_final: true,
        })?;
        return Ok(Some(BatchSummary {
            receipt: final_receipt,
            expected_input_data_hash: check.next_rolling_in,
            expected_output_data_hash: next_rolling_out,
            batch_count: check.batch_index.saturating_add(1),
        }));
    }
    if data_plane.bytes.is_none() {
        return Err(DispatchErr::provider(
            "process-port invoke_transform_batch batch missing data-plane payload bytes",
        ));
    }
    on_batch(seaglass_registry_model::TransformBatch {
        output: data_plane,
        output_schema,
        batch_index: check.batch_index,
        is_final: false,
    })?;
    Ok(None)
}

fn verify_batch_headers_and_payload(
    ctx: &BatchContext<'_>,
    check: &BatchVerification,
    state: &mut BatchState,
) -> Result<VerifiedBatchParts, DispatchErr> {
    debug_assert!(!check.next_rolling_in.is_empty());
    debug_assert!(ctx.effective_limits.max_rows > 0);
    let parts = &check.parts;
    let is_meta_matching = parts.batch_index == check.batch_index
        && parts.is_final == check.is_final
        && parts.rolling_input_data_hash == check.next_rolling_in;
    if !is_meta_matching {
        return Err(DispatchErr::provider(
            "invoke_transform_batch returned mismatched batch_index, is_final, or rolling input digest",
        ));
    }
    if parts.output.batch_index != Some(check.batch_index)
        || parts.output.is_final != Some(check.is_final)
    {
        return Err(DispatchErr::provider(
            "invoke_transform_batch output payload batch_index or is_final mismatch",
        ));
    }
    super::super::policy::validate_source_output_schema(&parts.output_schema)
        .map_err(DispatchErr::provider)?;
    match &state.first_schema {
        None => state.first_schema = Some(parts.output_schema.clone()),
        Some(expected_schema) if *expected_schema != parts.output_schema => {
            return Err(DispatchErr::provider(
                "invoke_transform_batch output_schema drifted mid-stream",
            ));
        }
        Some(_) => {}
    }
    let data_plane = ctx.host.decode_inbound_payload(
        parts.output.clone(),
        ctx.effective_limits,
        "invoke_transform_batch",
        ctx.child_pid,
    )?;
    let next_rolling_out = seaglass_registry_model::stream_rolling_blake3_step(
        state.rolling_out.as_deref(),
        check.batch_index,
        &data_plane.data_hash,
    );
    if parts.rolling_output_data_hash != next_rolling_out {
        return Err(DispatchErr::provider(
            "invoke_transform_batch rolling BLAKE3 output Merkle digest mismatch",
        ));
    }
    state.total_output_rows = state
        .total_output_rows
        .saturating_add(data_plane.row_count.unwrap_or(0));
    if state.total_output_rows > ctx.effective_limits.max_rows {
        return Err(DispatchErr::provider(
            "chunked invoke_transform_batch cumulative output rows exceed host max_rows",
        ));
    }
    if let Some(receipt_ref) = parts.receipt.as_ref() {
        super::decode::validate_receipt_provenance(receipt_ref, ctx.effective_limits)?;
    }
    Ok((
        data_plane,
        parts.output_schema.clone(),
        parts.receipt.clone(),
        next_rolling_out,
    ))
}
