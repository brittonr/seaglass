#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambiguous_params,
        reason = "the published connector compatibility helper preserves function, label, and value strings"
    )
)]
pub fn ensure_allowed(
    function: &str,
    label: &str,
    value: &str,
    allowed: &[String],
) -> RegistryResult<()> {
    if allowed.iter().any(|item| item == value) {
        Ok(())
    } else {
        Err(local_endpoint_denied(
            function,
            format!("{label} is not host-approved"),
        ))
    }
}

pub fn ensure_local_endpoint_allowed(
    function: &str,
    required: &[ProviderCapability],
    request_allowed: &[ProviderCapability],
    host_allowed: &[ProviderCapability],
) -> RegistryResult<()> {
    validate_local_capabilities(function, required, request_allowed)?;
    validate_local_capabilities(function, required, host_allowed)?;
    validate_local_capabilities(function, request_allowed, host_allowed)
}

fn validate_local_capabilities(
    function: &str,
    required: &[ProviderCapability],
    allowed: &[ProviderCapability],
) -> RegistryResult<()> {
    validate_capabilities(required, allowed).map_err(|error| {
        TransformRegistryError::LocalEndpointDenied {
            function: function.to_string(),
            reason: error.message,
        }
    })
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::too_many_parameters,
        reason = "the published receipt compatibility helper preserves separate optional hash facts"
    )
)]
pub fn local_endpoint_receipt<Request>(
    request: &Request,
    mode: ExecutionMode,
    capabilities_used: Vec<ProviderCapability>,
    output_schema_hash: Option<String>,
    output_data_hash: Option<String>,
    input_schema_hash: Option<String>,
    input_data_hash: Option<String>,
) -> ExecutionReceipt
where
    Request: LocalEndpointRequest,
{
    ExecutionReceipt {
        provider: request.provider().to_string(),
        provider_version: env!("CARGO_PKG_VERSION").to_string(),
        abi_version: PLUGIN_ABI_VERSION.to_string(),
        operation: request.endpoint().to_string(),
        mode,
        product_kind: Some(product_kind_for_execution_mode(mode)),
        artifact_fingerprint: None,
        manifest_fingerprint: None,
        policy_fingerprint: None,
        runtime_budget_identity: None,
        adapter_fingerprint: None,
        params_hash: local_hash_json(request.params()),
        input_schema_hash,
        input_data_hash,
        plan_hash: None,
        runner_hash: None,
        output_schema_hash,
        output_data_hash,
        capabilities_used,
        cache_decision: CacheDecision::NotEligible,
        cache_denial_reason: Some(
            CacheDenialReason::AuthorityBearingCapabilityRequiresExplicitPolicy,
        ),
        endpoint_ref: Some(format!("{}/{}", request.provider(), request.endpoint())),
        credential_ref_hash: None,
        idempotency_key: None,
        transaction_ref: None,
        status: ExecutionReceiptStatus::Succeeded,
        diagnostics: Vec::new(),
        provenance_edges: Vec::new(),
    }
}

pub fn product_kind_for_execution_mode(mode: ExecutionMode) -> ProductKind {
    match mode {
        ExecutionMode::PlanLowered => ProductKind::DeclarativeTransformPlanProvider,
        ExecutionMode::MaterializedRun | ExecutionMode::TransformExecute => {
            ProductKind::MaterializedDataProvider
        }
        ExecutionMode::SourceRead => ProductKind::SourceProvider,
        ExecutionMode::SinkWrite => ProductKind::SinkProvider,
    }
}

pub trait LocalEndpointRequest {
    fn provider(&self) -> &str;
    fn endpoint(&self) -> &str;
    fn params(&self) -> &std::collections::BTreeMap<String, AbiValue>;
}

impl LocalEndpointRequest for SourceRequest {
    fn provider(&self) -> &str {
        &self.provider
    }
    fn endpoint(&self) -> &str {
        &self.endpoint
    }
    fn params(&self) -> &std::collections::BTreeMap<String, AbiValue> {
        &self.params
    }
}

impl LocalEndpointRequest for SinkRequest {
    fn provider(&self) -> &str {
        &self.provider
    }
    fn endpoint(&self) -> &str {
        &self.endpoint
    }
    fn params(&self) -> &std::collections::BTreeMap<String, AbiValue> {
        &self.params
    }
}

const DATA_PLANE_FORMAT_PARAM: &str = "format";

pub fn request_format(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<DataPlaneFormat> {
    match string_param(params, DATA_PLANE_FORMAT_PARAM) {
        Some("arrow_ipc") => Ok(DataPlaneFormat::ArrowIpc),
        Some("parquet") => Ok(DataPlaneFormat::Parquet),
        Some(_) => Err(local_endpoint_failed(
            function,
            "unsupported data-plane format",
        )),
        None => Err(local_endpoint_failed(
            function,
            "missing required format parameter",
        )),
    }
}

pub fn string_param<'a>(
    params: &'a std::collections::BTreeMap<String, AbiValue>,
    name: &str,
) -> Option<&'a str> {
    match params.get(name) {
        Some(AbiValue::String(value)) => Some(value.as_str()),
        Some(
            AbiValue::Null
            | AbiValue::Bool(_)
            | AbiValue::I64(_)
            | AbiValue::F64(_)
            | AbiValue::Array(_)
            | AbiValue::Object(_),
        )
        | None => None,
    }
}

pub fn local_payload(
    format: DataPlaneFormat,
    bytes: Vec<u8>,
    artifact_ref: &str,
    schema_hash: String,
    row_count: Option<u64>,
) -> DataPlanePayload {
    let data_hash = blake3::hash(&bytes).to_hex().to_string();
    DataPlanePayload {
        format,
        byte_count: bytes.len() as u64,
        bytes: Some(bytes),
        artifact_ref: Some(artifact_ref.to_string()),
        row_count,
        schema_hash,
        data_hash,
    }
}

pub fn local_hash_json<T: serde::Serialize>(value: &T) -> String {
    let bytes = serde_json::to_vec(value).unwrap_or_default();
    blake3::hash(&bytes).to_hex().to_string()
}

pub fn effective_limits(host: AbiLimits, request: AbiLimits) -> AbiLimits {
    AbiLimits {
        max_name_bytes: host.max_name_bytes.min(request.max_name_bytes),
        max_parameters: host.max_parameters.min(request.max_parameters),
        max_plan_depth: host.max_plan_depth.min(request.max_plan_depth),
        max_plan_steps: host.max_plan_steps.min(request.max_plan_steps),
        max_payload_bytes: host.max_payload_bytes.min(request.max_payload_bytes),
        max_rows: host.max_rows.min(request.max_rows),
        max_endpoint_bytes: host.max_endpoint_bytes.min(request.max_endpoint_bytes),
    }
}

pub fn local_endpoint_failed(function: &str, reason: impl ToString) -> TransformRegistryError {
    TransformRegistryError::LocalEndpointFailed {
        function: function.to_string(),
        reason: reason.to_string(),
    }
}

pub fn local_endpoint_denied(function: &str, reason: impl ToString) -> TransformRegistryError {
    TransformRegistryError::LocalEndpointDenied {
        function: function.to_string(),
        reason: reason.to_string(),
    }
}

pub fn ensure_shared_sink_admitted(
    function: &str,
    facts: &SharedSinkPolicyFacts,
) -> RegistryResult<()> {
    let decision = evaluate_shared_sink_policy(facts);
    if decision.admitted {
        return Ok(());
    }
    Err(local_endpoint_denied(
        function,
        format!(
            "shared sink admission denied {:?}: {}",
            decision.denial_class,
            decision
                .diagnostic
                .unwrap_or_else(|| "no diagnostic".to_string())
        ),
    ))
}
