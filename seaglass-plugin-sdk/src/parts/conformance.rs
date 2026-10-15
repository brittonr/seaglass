pub fn string_parameter(name: &str, required: bool) -> Result<ParameterField, SdkBuildError> {
    require_non_empty(RequiredText {
        field: "parameter_name",
        value: name,
    })?;
    Ok(ParameterField {
        name: name.to_string(),
        value_type: ParameterValueType::String,
        required,
        description: String::new(),
        default_value: None,
    })
}

pub fn same_schema_declarative_operation(
    name: &str,
    parameters: Vec<ParameterField>,
) -> Result<OperationMetadata, SdkBuildError> {
    require_non_empty(RequiredText {
        field: "operation_name",
        value: name,
    })?;
    Ok(OperationMetadata {
        name: name.to_string(),
        display_name: name.to_string(),
        description: String::new(),
        parameter_schema: ParameterSchema {
            fields: parameters,
            allow_extra: false,
        },
        input_schema: TableSchemaRef::Any,
        output_schema: TableSchemaRef::SameAsInput,
        capabilities: vec![ProviderCapability::PureTransformPlan],
        deterministic: true,
    })
}

pub fn validate_ok(output_schema: TableSchema) -> ValidateResponse {
    ValidateResponse {
        valid: true,
        output_schema: Some(output_schema),
        diagnostics: Vec::new(),
        requested_capabilities: vec![ProviderCapability::PureTransformPlan],
    }
}

const REQUIRED_MANIFEST_FIELD_COUNT: usize = 3;
const MANIFEST_POLICY_CHECK_COUNT: usize = 3;
const VALIDATION_STATUS_CHECK_COUNT: usize = 1;
const PLAN_POLICY_CHECK_COUNT: usize = 2;

struct DiagnosticRequest<'a> {
    code: &'static str,
    message: &'a str,
}

struct DiagnosticCapacity(usize);

pub fn evaluate_conformance(
    fixture: &PluginConformanceFixture,
    policy: &PluginConformancePolicy,
) -> PluginConformanceReport {
    let manifest = manifest_conformance_diagnostics(fixture, policy);
    let validation = validation_conformance_diagnostics(fixture);
    let planning = planning_conformance_diagnostics(fixture, policy);
    let diagnostic_capacity = DiagnosticCapacity(
        manifest
            .len()
            .saturating_add(validation.len())
            .saturating_add(planning.len()),
    );
    let mut diagnostics = Vec::with_capacity(diagnostic_capacity.0);
    diagnostics.extend(manifest);
    diagnostics.extend(validation);
    diagnostics.extend(planning);
    debug_assert_eq!(diagnostics.len(), diagnostic_capacity.0);
    debug_assert!(diagnostics.capacity() >= diagnostic_capacity.0);

    let is_installable = diagnostics
        .iter()
        .all(|diagnostic| conformance_diagnostic_is_non_blocking(&diagnostic.code));
    PluginConformanceReport {
        installable: is_installable,
        diagnostics,
    }
}

fn manifest_conformance_diagnostics(
    fixture: &PluginConformanceFixture,
    policy: &PluginConformancePolicy,
) -> Vec<ConformanceDiagnostic> {
    let decision =
        evaluate_abi_version(&fixture.manifest.abi_version, &default_abi_version_policy());
    let abi_diagnostic_count = decision.diagnostics.len();
    let expected_diagnostic_count = abi_diagnostic_count
        .saturating_add(REQUIRED_MANIFEST_FIELD_COUNT)
        .saturating_add(MANIFEST_POLICY_CHECK_COUNT);
    let mut diagnostics = Vec::with_capacity(expected_diagnostic_count);
    diagnostics.extend(abi_version_diagnostics(decision));
    diagnostics.extend(required_manifest_field_diagnostics(&fixture.manifest));
    diagnostics.extend(abi_result_diagnostic(
        "invalid_manifest",
        validate_plugin_manifest(&fixture.manifest, policy.limits),
    ));
    diagnostics.extend(abi_result_diagnostic(
        "denied_manifest_capability",
        validate_capabilities(
            &fixture.manifest.provider.capabilities,
            &policy.allowed_capabilities,
        ),
    ));
    diagnostics.extend(abi_result_diagnostic(
        "denied_validate_capability",
        validate_capabilities(
            &fixture.validate_response.requested_capabilities,
            &policy.allowed_capabilities,
        ),
    ));
    debug_assert!(diagnostics.capacity() >= expected_diagnostic_count);
    debug_assert!(diagnostics.len() >= abi_diagnostic_count);
    diagnostics
}

fn validation_conformance_diagnostics(
    fixture: &PluginConformanceFixture,
) -> Vec<ConformanceDiagnostic> {
    let expected_diagnostic_count = fixture
        .validate_response
        .diagnostics
        .len()
        .saturating_add(VALIDATION_STATUS_CHECK_COUNT);
    let mut diagnostics = Vec::with_capacity(expected_diagnostic_count);
    if !fixture.validate_response.valid {
        diagnostics.push(diagnostic(DiagnosticRequest {
            code: "invalid_validate_response",
            message: "validate response marked the fixture invalid",
        }));
    }
    for abi_diagnostic in &fixture.validate_response.diagnostics {
        if abi_diagnostic.severity == DiagnosticSeverity::Error {
            diagnostics.push(diagnostic(DiagnosticRequest {
                code: "validate_response_error",
                message: &abi_diagnostic.message,
            }));
        }
    }
    debug_assert!(diagnostics.capacity() >= expected_diagnostic_count);
    debug_assert!(diagnostics.len() <= expected_diagnostic_count);
    diagnostics
}

fn planning_conformance_diagnostics(
    fixture: &PluginConformanceFixture,
    policy: &PluginConformancePolicy,
) -> Vec<ConformanceDiagnostic> {
    let expected_diagnostic_count = fixture
        .plan_response
        .diagnostics
        .len()
        .saturating_add(PLAN_POLICY_CHECK_COUNT);
    let mut diagnostics = Vec::with_capacity(expected_diagnostic_count);
    match &fixture.plan_response.plan {
        Some(plan) => {
            diagnostics.extend(abi_result_diagnostic(
                "invalid_plan_bounds",
                validate_transform_plan(plan, policy.limits),
            ));
            let runtime_policy = seaglass_registry_model::DeclarativePluginRuntimePolicy {
                limits: policy.limits,
                allowed_capabilities: policy.allowed_capabilities.clone(),
                materialized_run: seaglass_registry_model::MaterializedRunPolicy::Deny,
                supported_plan_ops: seaglass_registry_model::first_supported_declarative_plan_ops(),
            };
            diagnostics.extend(abi_result_diagnostic(
                "invalid_plan_policy",
                validate_and_lower_declarative_plan(plan, &runtime_policy),
            ));
        }
        None => diagnostics.push(diagnostic(DiagnosticRequest {
            code: "missing_plan_response",
            message: "plan response did not include a declarative plan",
        })),
    }
    for abi_diagnostic in &fixture.plan_response.diagnostics {
        if abi_diagnostic.severity == DiagnosticSeverity::Error {
            diagnostics.push(diagnostic(DiagnosticRequest {
                code: "plan_response_error",
                message: &abi_diagnostic.message,
            }));
        }
    }
    debug_assert!(diagnostics.capacity() >= expected_diagnostic_count);
    debug_assert!(diagnostics.len() <= expected_diagnostic_count);
    diagnostics
}

fn conformance_diagnostic_is_non_blocking(code: &str) -> bool {
    matches!(code, "abi_version_compatible" | "abi_version_deprecated")
}

fn required_manifest_field_diagnostics(manifest: &PluginManifest) -> Vec<ConformanceDiagnostic> {
    let mut diagnostics = Vec::with_capacity(REQUIRED_MANIFEST_FIELD_COUNT);
    if manifest.provider.name.trim().is_empty() {
        diagnostics.push(diagnostic(DiagnosticRequest {
            code: "invalid_manifest",
            message: "provider name is required",
        }));
    }
    if manifest.provider.version.trim().is_empty() {
        diagnostics.push(diagnostic(DiagnosticRequest {
            code: "invalid_manifest",
            message: "provider version is required",
        }));
    }
    if manifest.provider.display_name.trim().is_empty() {
        diagnostics.push(diagnostic(DiagnosticRequest {
            code: "invalid_manifest",
            message: "provider display name is required",
        }));
    }
    debug_assert!(diagnostics.capacity() >= REQUIRED_MANIFEST_FIELD_COUNT);
    debug_assert!(diagnostics.len() <= REQUIRED_MANIFEST_FIELD_COUNT);
    diagnostics
}

fn abi_version_diagnostics(decision: AbiVersionDecision) -> Vec<ConformanceDiagnostic> {
    decision
        .diagnostics
        .into_iter()
        .map(|diagnostic| ConformanceDiagnostic {
            code: diagnostic.code,
            message: diagnostic.message,
        })
        .collect()
}

fn abi_result_diagnostic<T>(
    code: &'static str,
    result: Result<T, AbiError>,
) -> Option<ConformanceDiagnostic> {
    result.err().map(|error| {
        diagnostic(DiagnosticRequest {
            code,
            message: &error.message,
        })
    })
}

fn diagnostic(request: DiagnosticRequest<'_>) -> ConformanceDiagnostic {
    ConformanceDiagnostic {
        code: request.code.to_string(),
        message: request.message.to_string(),
    }
}

fn layer_report(
    layer: &str,
    report: &PluginConformanceReport,
    codes: &[&'static str],
) -> ConformanceLayerDiagnostics {
    let diagnostics = report
        .diagnostics
        .iter()
        .filter(|diagnostic| codes.contains(&diagnostic.code.as_str()))
        .cloned()
        .collect();
    ConformanceLayerDiagnostics {
        layer: layer.to_string(),
        diagnostics,
    }
}
