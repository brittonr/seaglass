type EndpointSpec = seaglass_kernel::pipeline::config::ProviderEndpointSpec;
type ExecError = crate::executor::ExecutorError;
type EndpointCapability = seaglass_registry_model::ProviderHostCapability;
type ProviderReceipt = seaglass_registry_model::ExecutionReceipt;
type SinkPlan = crate::executor::planner::ExecutionSinkPlan;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "preserves public plan_sink(endpoint, host, max_rows, max_bytes) signature"
    )
)]
pub fn plan_sink(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
    max_rows: u64,
    max_bytes: u64,
) -> Result<SinkPlan, ExecError> {
    debug_assert_ne!(endpoint.provider().len(), 0);
    debug_assert_ne!(endpoint.endpoint().len(), 0);
    let policy = host.0.endpoint_policy_for_provider(endpoint.provider());
    let resolved = crate::provider_boundary::resolve_pipeline_sink(
        &*host.0,
        crate::provider_boundary::ProviderEndpointInvocation::new(
            endpoint.provider(),
            endpoint.endpoint(),
            "io.sink",
        ),
    )
    .ok_or_else(|| ExecError::Configuration("unregistered sink endpoint".into()))?;
    super::first::invocation(endpoint, &resolved.endpoint, &policy, "io.sink")?;
    let facts = host
        .0
        .sink_facts(
            endpoint,
            max_rows.min(policy.limits.max_rows),
            max_bytes.min(policy.limits.max_payload_bytes),
        )
        .map_err(super::first::adapter_error_to_executor)?;
    super::seventh::ensure_plan_idempotency_invariants(
        facts.require_idempotency,
        facts.idempotency_key.as_deref(),
    )?;
    crate::executor::planner::provider_endpoint_sink_plan(facts, true)
}

/// Publish using fresh host admission facts when no execution plan was supplied.
pub fn write_sink(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
    output: &polars::prelude::DataFrame,
) -> Result<ProviderReceipt, ExecError> {
    let limits = host
        .0
        .endpoint_policy_for_provider(endpoint.provider())
        .limits;
    let plan = plan_sink(endpoint, host, limits.max_rows, limits.max_payload_bytes)?;
    write_sink_with_plan(endpoint, host, output, &plan)
}

pub fn write_sink_with_plan(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
    output: &polars::prelude::DataFrame,
    plan: &SinkPlan,
) -> Result<ProviderReceipt, ExecError> {
    write_sink_with_plan_detailed(endpoint, host, output, plan).map_err(|failure| failure.error)
}

/// Publish a table in bounded O(batch) chunks over `InvokeSinkBatch` when supported.
pub fn write_sink_chunked(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
    output: &polars::prelude::DataFrame,
    plan: &SinkPlan,
    batch_rows: u64,
) -> Result<ProviderReceipt, ExecError> {
    let rows = usize::try_from(batch_rows.max(1)).map_err(|_| {
        ExecError::BoundaryViolation("provider sink batch_rows exceeds addressable bound".into())
    })?;
    write_sink_with_plan_mode(endpoint, host, output, plan, Some(rows))
        .map_err(|failure| failure.error)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "PartialEq comparisons on String/Option fields are not const fn on stable Rust"
    )
)]
fn plan_matches_admitted_facts(
    plan: &SinkPlan,
    admitted: &seaglass_registry_model::SharedSinkPolicyFacts,
) -> bool {
    let is_target_matching = plan.target == admitted.target && plan.format == admitted.format;
    let is_mode_matching =
        plan.write_mode == admitted.write_mode && plan.allow_overwrite == admitted.allow_overwrite;
    let is_idempotency_matching = plan.require_idempotency == admitted.require_idempotency
        && plan.idempotency_key == admitted.idempotency_key;
    is_target_matching && is_mode_matching && is_idempotency_matching
}

fn output_matches_schema(output: &polars::prelude::DataFrame, columns: &[String]) -> bool {
    columns.is_empty()
        || output
            .columns()
            .iter()
            .map(|column| column.name().as_str())
            .eq(columns.iter().map(String::as_str))
}

fn validate_sink_admission_and_output(
    output: &polars::prelude::DataFrame,
    plan: &SinkPlan,
    admitted_now: &seaglass_registry_model::SharedSinkPolicyFacts,
    policy: &seaglass_registry_model::ProviderEndpointPolicy,
) -> Result<(), ExecError> {
    debug_assert!(policy.limits.max_payload_bytes > 0);
    debug_assert!(policy.limits.max_rows > 0 || output.height() == 0);
    if !seaglass_registry_model::evaluate_shared_sink_policy(admitted_now).admitted {
        return Err(ExecError::BoundaryViolation(
            "provider sink admission policy rejected current sink facts".into(),
        ));
    }
    if !plan_matches_admitted_facts(plan, admitted_now) {
        return Err(ExecError::BoundaryViolation(
            "provider sink plan no longer describes the requested endpoint".into(),
        ));
    }
    let output_rows = super::second::usize_to_u64(output.height())?;
    let is_row_limit_exceeded = output_rows > policy.limits.max_rows
        || plan.bounds.max_rows.is_some_and(|max| output_rows > max)
        || admitted_now
            .bounds
            .max_rows
            .is_some_and(|max| output_rows > max);
    let is_schema_matching = output_matches_schema(output, &plan.accepted_schema_columns)
        && output_matches_schema(output, &admitted_now.accepted_schema_columns);
    if is_row_limit_exceeded || !is_schema_matching {
        return Err(ExecError::BoundaryViolation(
            "provider sink output exceeds admitted rows or schema".into(),
        ));
    }
    Ok(())
}

pub(crate) fn write_sink_with_plan_detailed(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
    output: &polars::prelude::DataFrame,
    plan: &SinkPlan,
) -> Result<ProviderReceipt, super::first::ProviderSinkError> {
    write_sink_with_plan_mode(endpoint, host, output, plan, None)
}

pub(crate) fn write_sink_with_plan_detailed_with_batch(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
    output: &polars::prelude::DataFrame,
    plan: &SinkPlan,
    forced_batch_rows: Option<usize>,
) -> Result<ProviderReceipt, super::first::ProviderSinkError> {
    write_sink_with_plan_mode(
        endpoint,
        host,
        output,
        plan,
        forced_batch_rows.map(|rows| rows.max(1)),
    )
}

fn write_sink_with_plan_mode(
    endpoint: &EndpointSpec,
    host: &EndpointCapability,
    output: &polars::prelude::DataFrame,
    plan: &SinkPlan,
    forced_batch_rows: Option<usize>,
) -> Result<ProviderReceipt, super::first::ProviderSinkError> {
    debug_assert_ne!(endpoint.provider().len(), 0);
    debug_assert_ne!(endpoint.endpoint().len(), 0);
    let policy = host.0.endpoint_policy_for_provider(endpoint.provider());
    super::seventh::validate_sink_plan_policy(plan)?;
    let admitted_now = host
        .0
        .sink_facts(
            endpoint,
            policy.limits.max_rows,
            policy.limits.max_payload_bytes,
        )
        .map_err(super::first::adapter_error_to_executor)?;
    validate_sink_admission_and_output(output, plan, &admitted_now, &policy)?;
    let mut resolved = crate::provider_boundary::resolve_pipeline_sink(
        &*host.0,
        crate::provider_boundary::ProviderEndpointInvocation::new(
            endpoint.provider(),
            endpoint.endpoint(),
            "io.sink",
        ),
    )
    .ok_or_else(|| ExecError::Configuration("unregistered sink endpoint".into()))?;
    super::seventh::validate_sink_declaration(&resolved.endpoint, plan)?;
    resolved.invocation =
        super::first::invocation(endpoint, &resolved.endpoint, &policy, "io.sink")?;
    let actual_schema = super::second::dataframe_to_table_schema(output);
    seaglass_registry_model::validate_table_schema_matches(
        &resolved.endpoint.table_schema,
        &actual_schema,
    )
    .map_err(|error| ExecError::BoundaryViolation(error.message))?;
    let params_hash = super::first::endpoint_params_hash(&resolved.invocation.params)?;
    let mut byte_budget = policy.limits.max_payload_bytes;
    if let Some(plan_max) = plan.bounds.max_bytes {
        byte_budget = byte_budget.min(plan_max);
    }
    if let Some(admitted_max) = admitted_now.bounds.max_bytes {
        byte_budget = byte_budget.min(admitted_max);
    }
    let max_bytes = usize::try_from(byte_budget).map_err(|_| {
        ExecError::BoundaryViolation("provider sink max_bytes exceeds addressable bound".into())
    })?;
    let wire_format = super::seventh::select_sink_wire_format(plan, host, endpoint);
    let params = super::stream::SinkBatchParams {
        endpoint,
        plan,
        resolved,
        policy,
        params_hash: &params_hash,
        wire_format,
        max_bytes,
        batch_rows: forced_batch_rows
            .unwrap_or(super::stream::DEFAULT_SINK_BATCH_ROWS)
            .max(1),
    };
    dispatch_sink_with_mode(host, output, params, forced_batch_rows.is_some())
}

fn dispatch_sink_with_mode(
    host: &EndpointCapability,
    output: &polars::prelude::DataFrame,
    params: super::stream::SinkBatchParams<'_>,
    has_forced_batch: bool,
) -> Result<ProviderReceipt, super::first::ProviderSinkError> {
    debug_assert!(params.batch_rows > 0);
    debug_assert!(params.max_bytes > 0);
    if let Some(stream_host) = host.0.stream_host() {
        let is_chunked_mode = stream_host.supports_chunked_streaming(params.endpoint.provider())
            && (has_forced_batch || output.height() > super::stream::DEFAULT_SINK_BATCH_ROWS);
        if is_chunked_mode {
            return super::stream::write_sink_batches(stream_host, output, params);
        }
    }
    let payload = super::second::encode_provider_dataframe(
        output,
        params.wire_format,
        params.max_bytes,
        params.policy.limits,
    )?;
    let input_hash = payload.data_hash.clone();
    let response = crate::provider_boundary::dispatch_pipeline_sink(
        &*host.0,
        crate::provider_boundary::PipelineSinkDispatch {
            sink: params.resolved,
            policy: params.policy,
            input: payload,
        },
    )
    .map_err(|error| ExecError::BoundaryViolation(error.to_string()))?;
    super::seventh::verify_sink_receipt(
        response.receipt,
        params.endpoint,
        params.plan,
        params.params_hash,
        &input_hash,
    )
}
