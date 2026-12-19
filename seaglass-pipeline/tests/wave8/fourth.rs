const PRIMARY_SECOND_ID: i64 = 2;

pub(crate) fn build_source_frame(
    endpoint: &str,
) -> Result<polars::prelude::DataFrame, seaglass_registry_model::ProviderDispatchError> {
    debug_assert_ne!(endpoint.len(), 0);
    let frame = match endpoint {
        "primary_rows" => polars::prelude::df![
            "id" => [1_i64, PRIMARY_SECOND_ID],
            "dept_code" => ["D1", "D2"]
        ]
        .map_err(|err| {
            seaglass_registry_model::ProviderDispatchError::provider(format!("primary df: {err}"))
        })?,
        "lookup_table" => polars::prelude::df![
            "dept_code" => ["D1", "D2"],
            "dept_name" => ["Engineering", "Finance"]
        ]
        .map_err(|err| {
            seaglass_registry_model::ProviderDispatchError::provider(format!("lookup df: {err}"))
        })?,
        other => {
            return Err(seaglass_registry_model::ProviderDispatchError::provider(
                format!("unknown source endpoint: {other}"),
            ));
        }
    };
    debug_assert!(frame.height() > 0);
    Ok(frame)
}

pub(crate) fn build_source_receipt(
    request: seaglass_registry_model::SourceRequest,
    data_hash: String,
) -> Result<seaglass_registry_model::ExecutionReceipt, seaglass_registry_model::ProviderDispatchError>
{
    debug_assert_ne!(request.provider.len(), 0);
    debug_assert_ne!(data_hash.len(), 0);
    let endpoint_ref = Some(format!("redacted:Wave8Source:{}", request.endpoint));
    let hashed_params = crate::first::params_hash(&request.params)?;
    Ok(seaglass_registry_model::ExecutionReceipt {
        provider: request.provider,
        provider_version: crate::first::PROVIDER_VERSION.to_string(),
        abi_version: seaglass_registry_model::PLUGIN_ABI_VERSION.to_string(),
        operation: request.endpoint,
        mode: seaglass_registry_model::ExecutionMode::SourceRead,
        product_kind: None,
        artifact_fingerprint: None,
        manifest_fingerprint: None,
        policy_fingerprint: None,
        runtime_budget_identity: None,
        adapter_fingerprint: None,
        params_hash: hashed_params,
        input_schema_hash: None,
        input_data_hash: None,
        plan_hash: None,
        runner_hash: None,
        output_schema_hash: None,
        output_data_hash: Some(data_hash),
        capabilities_used: vec![
            seaglass_registry_model::ProviderCapability::SourceRead,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
        cache_decision: seaglass_registry_model::CacheDecision::NotEligible,
        cache_denial_reason: None,
        endpoint_ref,
        credential_ref_hash: None,
        idempotency_key: None,
        transaction_ref: None,
        status: seaglass_registry_model::ExecutionReceiptStatus::Succeeded,
        diagnostics: Vec::new(),
        provenance_edges: Vec::new(),
    })
}

pub(crate) fn build_transform_diagnostics() -> Vec<seaglass_registry_model::AbiDiagnostic> {
    let diagnostics = vec![
        seaglass_registry_model::AbiDiagnostic::new(
            seaglass_registry_model::DiagnosticSeverity::Warning,
            "cell_policy_warning",
            "department requires secondary review",
            None,
        )
        .with_row_index(1)
        .with_column("dept_name")
        .with_rule_id("RULE-DEPT-02")
        .with_fix_hint("confirm cost center mapping"),
        seaglass_registry_model::AbiDiagnostic::new(
            seaglass_registry_model::DiagnosticSeverity::Error,
            "secret_canary",
            "Bearer super-secret-canary-value",
            None,
        )
        .with_row_index(0)
        .with_column("/home/operator/private.csv")
        .with_rule_id("RULE-CANARY")
        .with_fix_hint("password=never-leak-this"),
    ];
    debug_assert_ne!(diagnostics.len(), 0);
    debug_assert_eq!(diagnostics[0].code, "cell_policy_warning");
    diagnostics
}

pub(crate) fn build_transform_receipt(
    request: seaglass_registry_model::TransformRequest,
    output_hash: String,
    should_fail_transform: bool,
) -> Result<seaglass_registry_model::ExecutionReceipt, seaglass_registry_model::ProviderDispatchError>
{
    debug_assert_ne!(request.provider.len(), 0);
    debug_assert_ne!(output_hash.len(), 0);
    let status = if should_fail_transform {
        seaglass_registry_model::ExecutionReceiptStatus::Failed
    } else {
        seaglass_registry_model::ExecutionReceiptStatus::Succeeded
    };
    let hashed_params = crate::first::params_hash(&request.params)?;
    Ok(seaglass_registry_model::ExecutionReceipt {
        provider: request.provider,
        provider_version: crate::first::PROVIDER_VERSION.to_string(),
        abi_version: seaglass_registry_model::PLUGIN_ABI_VERSION.to_string(),
        operation: request.endpoint,
        mode: seaglass_registry_model::ExecutionMode::TransformExecute,
        product_kind: None,
        artifact_fingerprint: None,
        manifest_fingerprint: None,
        policy_fingerprint: None,
        runtime_budget_identity: None,
        adapter_fingerprint: None,
        params_hash: hashed_params,
        input_schema_hash: None,
        input_data_hash: Some(request.input.data_hash),
        plan_hash: None,
        runner_hash: None,
        output_schema_hash: None,
        output_data_hash: Some(output_hash),
        capabilities_used: vec![
            seaglass_registry_model::ProviderCapability::TransformExecute,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
        cache_decision: seaglass_registry_model::CacheDecision::NotEligible,
        cache_denial_reason: None,
        endpoint_ref: Some("redacted:Wave8Transform:score_rows".to_string()),
        credential_ref_hash: None,
        idempotency_key: None,
        transaction_ref: None,
        status,
        diagnostics: build_transform_diagnostics(),
        provenance_edges: Vec::new(),
    })
}

pub(crate) fn build_payload(
    frame: &polars::prelude::DataFrame,
    bytes: Vec<u8>,
    data_hash: String,
) -> Result<seaglass_registry_model::DataPlanePayload, seaglass_registry_model::ProviderDispatchError>
{
    let row_count = u64::try_from(frame.height()).map_err(|err| {
        seaglass_registry_model::ProviderDispatchError::provider(format!(
            "row count fits u64: {err}"
        ))
    })?;
    let byte_count = u64::try_from(bytes.len()).map_err(|err| {
        seaglass_registry_model::ProviderDispatchError::provider(format!(
            "byte count fits u64: {err}"
        ))
    })?;
    debug_assert!(byte_count > 0);
    debug_assert_ne!(data_hash.len(), 0);
    Ok(seaglass_registry_model::DataPlanePayload {
        format: seaglass_registry_model::DataPlaneFormat::ArrowIpc,
        bytes: Some(bytes),
        artifact_ref: None,
        row_count: Some(row_count),
        byte_count,
        schema_hash: blake3::hash(format!("{:?}", frame.schema()).as_bytes())
            .to_hex()
            .to_string(),
        data_hash,
    })
}
