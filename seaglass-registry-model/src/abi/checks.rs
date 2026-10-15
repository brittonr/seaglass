/// Validate manifest and operation/endpoint metadata against ABI limits.
pub fn validate_plugin_manifest(
    manifest: &PluginManifest,
    limits: AbiLimits,
) -> Result<(), AbiError> {
    assert!(limits.max_name_bytes > 0);
    assert!(limits.max_endpoint_bytes > 0);

    validate_manifest_abi_version(&manifest.abi_version)?;
    validate_name(
        NameKind::Provider,
        &manifest.provider.name,
        limits.max_name_bytes,
    )?;
    validate_capabilities(
        &manifest.provider.capabilities,
        &manifest.provider.capabilities,
    )?;

    for operation in &manifest.operations {
        validate_name(NameKind::Operation, &operation.name, limits.max_name_bytes)?;
        validate_parameter_schema(&operation.parameter_schema, limits)?;
        validate_capabilities(&operation.capabilities, &manifest.provider.capabilities)?;
    }

    for endpoint in &manifest.source_endpoints {
        validate_endpoint_metadata(endpoint, limits, &manifest.provider.capabilities)?;
    }

    for endpoint in &manifest.sink_endpoints {
        validate_endpoint_metadata(endpoint, limits, &manifest.provider.capabilities)?;
        validate_sink_endpoint_declaration(endpoint)?;
    }

    Ok(())
}

fn validate_manifest_abi_version(version: &str) -> Result<(), AbiError> {
    let decision = evaluate_abi_version(version, &default_abi_version_policy());
    if decision.accepted {
        return Ok(());
    }
    let message = decision
        .diagnostics
        .first()
        .map_or("plugin ABI version is unsupported", |diagnostic| {
            diagnostic.message.as_str()
        });
    Err(manifest_error(message))
}

fn validate_endpoint_metadata(
    endpoint: &EndpointMetadata,
    limits: AbiLimits,
    provider_capabilities: &[ProviderCapability],
) -> Result<(), AbiError> {
    validate_name(
        NameKind::Endpoint,
        &endpoint.name,
        limits.max_endpoint_bytes,
    )?;
    validate_parameter_schema(&endpoint.parameter_schema, limits)?;
    validate_capabilities(&endpoint.capabilities, provider_capabilities)
}

fn validate_sink_endpoint_declaration(endpoint: &EndpointMetadata) -> Result<(), AbiError> {
    let Some(declaration) = endpoint.sink_declaration.as_ref() else {
        return Err(manifest_error(&format!(
            "sink endpoint '{}' is missing sink_declaration",
            endpoint.name
        )));
    };
    let validation = validate_plugin_sink_declaration(declaration);
    if validation.admitted {
        return Ok(());
    }
    let diagnostic = validation
        .diagnostics
        .first()
        .map(|diagnostic| diagnostic.message.as_str())
        .unwrap_or("sink declaration is invalid");
    Err(manifest_error(&format!(
        "sink endpoint '{}' declaration invalid: {diagnostic}",
        endpoint.name
    )))
}

/// Validate a parameter schema against ABI limits.
pub fn validate_parameter_schema(
    schema: &ParameterSchema,
    limits: AbiLimits,
) -> Result<(), AbiError> {
    validate_count(
        "parameter count",
        schema.fields.len(),
        limits.max_parameters,
    )?;
    for field in &schema.fields {
        validate_name(NameKind::Parameter, &field.name, limits.max_name_bytes)?;
    }
    Ok(())
}

/// Validate transform-plan bounds.
pub fn validate_transform_plan(plan: &TransformPlan, limits: AbiLimits) -> Result<(), AbiError> {
    validate_count("plan steps", plan.steps.len(), limits.max_plan_steps)?;
    if !plan.steps.is_empty() && limits.max_plan_depth == 0 {
        return Err(limit_error("plan depth exceeds max_plan_depth"));
    }
    for step in &plan.steps {
        validate_name(NameKind::PlanStep, &step.id, limits.max_name_bytes)?;
    }
    Ok(())
}

/// Validate bounded data-plane payload shape.
pub fn validate_data_plane_payload(
    payload: &DataPlanePayload,
    limits: AbiLimits,
) -> Result<(), AbiError> {
    assert!(limits.max_payload_bytes > 0);
    assert!(limits.max_rows > 0);

    if payload.byte_count > limits.max_payload_bytes {
        return Err(limit_error("payload byte_count exceeds max_payload_bytes"));
    }
    if let Some(bytes) = &payload.bytes {
        validate_count_u64(
            "inline payload bytes",
            bytes.len(),
            limits.max_payload_bytes,
        )?;
    }
    if let Some(row_count) = payload.row_count {
        if row_count > limits.max_rows {
            return Err(limit_error("row_count exceeds max_rows"));
        }
    }
    if let Some(artifact_ref) = &payload.artifact_ref {
        validate_name(
            NameKind::ArtifactRef,
            artifact_ref,
            limits.max_endpoint_bytes,
        )?;
    }
    Ok(())
}

/// Validate that all requested capabilities are present in the allowed policy set.
pub fn validate_capabilities(
    requested: &[ProviderCapability],
    allowed: &[ProviderCapability],
) -> Result<(), AbiError> {
    for capability in requested {
        if !allowed.contains(capability) {
            return Err(AbiError {
                code: AbiErrorCode::CapabilityDenied,
                message: format!("capability {capability:?} is not allowed"),
                provider: None,
                operation: None,
            });
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum NameKind {
    Provider,
    Operation,
    Endpoint,
    Parameter,
    PlanStep,
    ArtifactRef,
}

impl NameKind {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new ABI name kinds must fail compilation until their stable diagnostic label is defined"
        )
    )]
    const fn label(self) -> &'static str {
        match self {
            Self::Provider => "provider",
            Self::Operation => "operation",
            Self::Endpoint => "endpoint",
            Self::Parameter => "parameter",
            Self::PlanStep => "plan step",
            Self::ArtifactRef => "artifact_ref",
        }
    }
}

fn validate_name(kind: NameKind, value: &str, max_bytes: u32) -> Result<(), AbiError> {
    if count_exceeds(value.len(), u64::from(max_bytes)) {
        return Err(limit_error(&format!("{} exceeds byte limit", kind.label())));
    }
    Ok(())
}

fn validate_count(kind: &str, count: usize, max: u32) -> Result<(), AbiError> {
    validate_count_u64(kind, count, u64::from(max))
}

fn validate_count_u64(kind: &str, count: usize, max: u64) -> Result<(), AbiError> {
    if count_exceeds(count, max) {
        return Err(limit_error(&format!("{kind} exceeds limit")));
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked platform-width conversion uses the non-const TryFrom trait API"
    )
)]
fn count_exceeds(count: usize, max: u64) -> bool {
    match u64::try_from(count) {
        Ok(count) => count > max,
        Err(_) => true,
    }
}

fn limit_error(message: &str) -> AbiError {
    AbiError {
        code: AbiErrorCode::LimitExceeded,
        message: message.to_string(),
        provider: None,
        operation: None,
    }
}

fn manifest_error(message: &str) -> AbiError {
    AbiError {
        code: AbiErrorCode::InvalidManifest,
        message: message.to_string(),
        provider: None,
        operation: None,
    }
}

#[cfg(test)]
mod manifest_validation_tests {
    use super::*;

    const TEST_MAX_NAME_BYTES: u32 = 64;
    const TEST_MAX_PARAMETERS: u32 = 8;
    const TEST_MAX_PLAN_DEPTH: u32 = 4;
    const TEST_MAX_PLAN_STEPS: u32 = 8;
    const TEST_MAX_PAYLOAD_BYTES: u64 = 1024;
    const TEST_MAX_ROWS: u64 = 100;
    const TEST_MAX_ENDPOINT_BYTES: u32 = 64;
    const TEST_PROVIDER: &str = "fixture-provider";
    const TEST_VERSION: &str = "0.1.0";
    const TEST_SOURCE_ENDPOINT: &str = "read_fixture";
    const TEST_SINK_ENDPOINT: &str = "write_fixture";

    fn limits() -> AbiLimits {
        AbiLimits {
            max_name_bytes: TEST_MAX_NAME_BYTES,
            max_parameters: TEST_MAX_PARAMETERS,
            max_plan_depth: TEST_MAX_PLAN_DEPTH,
            max_plan_steps: TEST_MAX_PLAN_STEPS,
            max_payload_bytes: TEST_MAX_PAYLOAD_BYTES,
            max_rows: TEST_MAX_ROWS,
            max_endpoint_bytes: TEST_MAX_ENDPOINT_BYTES,
        }
    }

    fn provider() -> ProviderMetadata {
        ProviderMetadata {
            name: TEST_PROVIDER.to_string(),
            version: TEST_VERSION.to_string(),
            display_name: "Fixture provider".to_string(),
            description: "Fixture provider".to_string(),
            adapter: ProviderAdapterKind::StaticNative,
            capabilities: vec![
                ProviderCapability::SourceRead,
                ProviderCapability::SinkWrite,
            ],
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new endpoint modes must fail compilation until test manifest capabilities are mapped"
        )
    )]
    fn endpoint(
        name: &str,
        mode: EndpointMode,
        declaration: Option<PluginSinkDeclaration>,
    ) -> EndpointMetadata {
        EndpointMetadata {
            name: name.to_string(),
            mode,
            display_name: name.to_string(),
            description: name.to_string(),
            parameter_schema: ParameterSchema {
                fields: Vec::new(),
                allow_extra: false,
            },
            table_schema: TableSchemaRef::Any,
            capabilities: vec![match mode {
                EndpointMode::Source => ProviderCapability::SourceRead,
                EndpointMode::Sink => ProviderCapability::SinkWrite,
            }],
            sink_declaration: declaration,
        }
    }

    fn manifest(sink_declaration: Option<PluginSinkDeclaration>) -> PluginManifest {
        PluginManifest {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider: provider(),
            operations: Vec::new(),
            source_endpoints: vec![endpoint(TEST_SOURCE_ENDPOINT, EndpointMode::Source, None)],
            sink_endpoints: vec![endpoint(
                TEST_SINK_ENDPOINT,
                EndpointMode::Sink,
                sink_declaration,
            )],
        }
    }

    #[test]
    fn manifest_validation_accepts_sink_endpoint_declaration() {
        let manifest = manifest(Some(dry_run_plugin_sink_declaration()));

        validate_plugin_manifest(&manifest, limits())
            .expect("declared sink endpoint should pass manifest validation");
    }

    #[test]
    fn manifest_validation_rejects_missing_sink_endpoint_declaration() {
        let error = validate_plugin_manifest(&manifest(None), limits())
            .expect_err("sink endpoint without declaration should fail");

        assert_eq!(error.code, AbiErrorCode::InvalidManifest);
        assert!(error.message.contains("missing sink_declaration"));
    }

    #[test]
    fn manifest_validation_rejects_invalid_sink_endpoint_declaration() {
        let invalid = PluginSinkDeclaration {
            mode: PluginSinkWriteMode::Unsupported,
            supports_dry_run: false,
            requires_idempotency_key: false,
            supports_retry: false,
            supports_transactional_commit: false,
            supports_rollback: false,
            idempotency_key_scope: None,
        };
        let error = validate_plugin_manifest(&manifest(Some(invalid)), limits())
            .expect_err("invalid sink declaration should fail");

        assert_eq!(error.code, AbiErrorCode::InvalidManifest);
        assert!(error.message.contains("declaration invalid"));
    }
}
