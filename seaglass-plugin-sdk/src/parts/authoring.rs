pub fn fixture_json(fixture: &PluginConformanceFixture) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(fixture)
}

pub fn sdk_authoring_scaffold(provider_name: &str) -> Result<SdkAuthoringScaffold, SdkBuildError> {
    let fixture = sdk_authoring_fixture(provider_name)?;
    Ok(SdkAuthoringScaffold {
        template_version: SDK_AUTHORING_TEMPLATE_VERSION.to_string(),
        provider_name: provider_name.to_string(),
        manifest: fixture.manifest.clone(),
        fixture,
        commands: sdk_authoring_commands(),
        next_steps: vec![
            "write plugin-owned validation tests".to_string(),
            "run seaglass-plugin-conformance validate <fixture.json>".to_string(),
            "review denied capabilities before requesting installation".to_string(),
        ],
    })
}

pub fn sdk_authoring_fixture(
    provider_name: &str,
) -> Result<PluginConformanceFixture, SdkBuildError> {
    let schema = TableSchemaBuilder::new()
        .field(SDK_AUTHORING_DEFAULT_INPUT_FIELD, AbiDataType::Utf8, false)?
        .build()?;
    let operation = same_schema_declarative_operation(
        SDK_AUTHORING_DEFAULT_OPERATION,
        vec![string_parameter(SDK_AUTHORING_DEFAULT_OUTPUT_FIELD, true)?],
    )?;
    let manifest = ManifestBuilder::declarative_provider(
        provider_name,
        SDK_AUTHORING_DEFAULT_PROVIDER_VERSION,
    )?
    .description("Generated declarative Seaglass provider scaffold")
    .operation(operation)
    .build();
    let plan = declarative_plan(vec![add_literal_column_step(
        SDK_AUTHORING_DEFAULT_STEP_ID,
        SDK_AUTHORING_DEFAULT_OUTPUT_FIELD,
        AbiValue::String(SDK_AUTHORING_DEFAULT_LITERAL.to_string()),
    )?]);
    let fixture = PluginConformanceFixture {
        manifest,
        validate_response: validate_ok(schema),
        plan_response: PlanResponse {
            plan: Some(plan),
            diagnostics: Vec::new(),
        },
    };
    debug_assert_eq!(fixture.manifest.provider.name, provider_name);
    debug_assert!(fixture.plan_response.plan.is_some());
    Ok(fixture)
}

pub fn sdk_authoring_schema_inventory() -> SdkAbiSchemaInventory {
    SdkAbiSchemaInventory {
        template_version: SDK_AUTHORING_TEMPLATE_VERSION.to_string(),
        abi_version: SDK_ABI_VERSION.to_string(),
        manifest_fields: string_vec(&SDK_AUTHORING_MANIFEST_FIELDS),
        fixture_fields: string_vec(&SDK_AUTHORING_FIXTURE_FIELDS),
        capability_names: sdk_authoring_capability_names(),
        diagnostic_codes: string_vec(&SDK_AUTHORING_DIAGNOSTIC_CODES),
        command_limits: sdk_authoring_command_limits(default_sdk_limits()),
        commands: sdk_authoring_commands(),
    }
}

pub fn explain_sdk_diagnostic(code: &str) -> SdkDiagnosticExplanation {
    let is_known = SDK_AUTHORING_DIAGNOSTIC_CODES.contains(&code);
    SdkDiagnosticExplanation {
        code: code.to_string(),
        known: is_known,
        layer: diagnostic_layer(code).to_string(),
        next_step: diagnostic_next_step(code),
    }
}

pub fn validate_sdk_template_drift(template: &str) -> SdkTemplateDriftReport {
    let inventory = sdk_authoring_schema_inventory();
    let token_groups = [
        inventory.manifest_fields.as_slice(),
        inventory.fixture_fields.as_slice(),
        inventory.capability_names.as_slice(),
        inventory.diagnostic_codes.as_slice(),
        inventory.commands.as_slice(),
    ];
    let token_count = token_groups.iter().map(|tokens| tokens.len()).sum();
    let mut missing_tokens = Vec::with_capacity(token_count);
    for tokens in token_groups {
        missing_tokens.extend(collect_missing_tokens(template, tokens));
    }
    SdkTemplateDriftReport {
        valid: missing_tokens.is_empty(),
        missing_tokens,
    }
}

pub fn render_sdk_authoring_status(provider_name: &str) -> Result<String, SdkBuildError> {
    let fixture = sdk_authoring_fixture(provider_name)?;
    let report = operator_status_report(&fixture);
    Ok(render_operator_status_text(&report))
}

fn sdk_authoring_commands() -> Vec<String> {
    string_vec(&SDK_AUTHORING_REQUIRED_COMMANDS)
}

fn sdk_authoring_capability_names() -> Vec<String> {
    vec![
        capability_name(ProviderCapability::PureTransformPlan),
        capability_name(ProviderCapability::MaterializedRun),
        capability_name(ProviderCapability::CredentialRef),
        capability_name(ProviderCapability::Network),
        capability_name(ProviderCapability::FilesystemRead),
        capability_name(ProviderCapability::FilesystemWrite),
    ]
}

fn sdk_authoring_command_limits(limits: AbiLimits) -> SdkAuthoringCommandLimits {
    SdkAuthoringCommandLimits {
        max_name_bytes: limits.max_name_bytes,
        max_parameters: limits.max_parameters,
        max_plan_depth: limits.max_plan_depth,
        max_plan_steps: limits.max_plan_steps,
        max_payload_bytes: limits.max_payload_bytes,
        max_rows: limits.max_rows,
        max_endpoint_bytes: limits.max_endpoint_bytes,
    }
}

fn collect_missing_tokens(template: &str, tokens: &[String]) -> Vec<String> {
    tokens
        .iter()
        .filter(|token| !template.contains(token.as_str()))
        .cloned()
        .collect()
}

fn string_vec(tokens: &[&str]) -> Vec<String> {
    tokens.iter().map(|token| (*token).to_string()).collect()
}

fn capability_name(capability: ProviderCapability) -> String {
    format!("{capability:?}")
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable string pattern matching is not const-compatible"
    )
)]
fn diagnostic_layer(code: &str) -> &'static str {
    match code {
        "abi_version_compatible"
        | "abi_version_deprecated"
        | "abi_version_removed"
        | "abi_version_downgrade_rejected"
        | "abi_version_future_unknown"
        | "abi_version_malformed"
        | "invalid_manifest" => "manifest",
        "denied_manifest_capability" | "denied_validate_capability" => "policy",
        "invalid_validate_response" | "validate_response_error" => "validation",
        "invalid_plan_bounds"
        | "invalid_plan_policy"
        | "missing_plan_response"
        | "plan_response_error" => "planning",
        _ => "unknown",
    }
}
