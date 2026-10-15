#[test]
fn conformance_rejects_invalid_plan() {
    let mut fixture = good_fixture();
    fixture.plan_response.plan = Some(TransformPlan {
        steps: vec![TransformPlanStep {
            id: TEST_STEP_ID.to_string(),
            op: TransformPlanOp::RenameColumn {
                from: TEST_FIELD_NAME.to_string(),
                to: "new".to_string(),
            },
        }],
        output_schema: TableSchemaRef::SameAsInput,
        required_capabilities: vec![ProviderCapability::MaterializedRun],
    });
    let policy = default_declarative_conformance_policy();

    let report = evaluate_conformance(&fixture, &policy);

    assert!(!report.installable);
    assert_has_code(&report, "invalid_plan_policy");
}

#[test]
fn operator_status_report_groups_capability_risks_and_absent_state() {
    let mut fixture = good_fixture();
    fixture
        .manifest
        .provider
        .capabilities
        .push(ProviderCapability::Network);
    fixture.validate_response.requested_capabilities = vec![
        ProviderCapability::PureTransformPlan,
        ProviderCapability::Network,
    ];

    let report = operator_status_report(&fixture);
    let json = operator_status_json(&report).expect("status serializes");
    let text = render_operator_status_text(&report);

    assert_eq!(report.manifest_state.state, STATUS_PRESENT);
    assert_eq!(report.lockfile_state.state, STATUS_NOT_PROVIDED);
    assert_eq!(report.last_receipt.state, STATUS_NOT_PROVIDED);
    assert_eq!(report.admission.state, STATUS_REJECTED);
    assert!(
        report
            .policy
            .fingerprint
            .starts_with(POLICY_FINGERPRINT_PREFIX)
    );
    assert!(
        report
            .capability_groups
            .iter()
            .any(|group| group.risk == CapabilityRisk::PurePlanning && !group.authority_bearing)
    );
    assert!(report.capability_groups.iter().any(|group| {
        group.risk == CapabilityRisk::ExternalAuthority
            && group.authority_bearing
            && group.capabilities.contains(&ProviderCapability::Network)
            && group.next_step.is_some()
    }));
    assert!(json.contains("\"manifest_state\""));
    assert!(json.contains("\"capability_groups\""));
    assert!(text.contains(STATUS_TEXT_HEADER));
    assert!(text.contains(TEST_PROVIDER_NAME));
}

#[test]
fn operator_status_redacts_sensitive_diagnostics_and_endpoint_names() {
    let mut fixture = good_fixture();
    fixture.manifest.source_endpoints.push(EndpointMetadata {
        name: "https://example.test/secret-token".to_string(),
        mode: seaglass_registry_model::EndpointMode::Source,
        display_name: "Sensitive endpoint".to_string(),
        description: "fixture".to_string(),
        parameter_schema: ParameterSchema {
            fields: Vec::new(),
            allow_extra: false,
        },
        table_schema: TableSchemaRef::Any,
        capabilities: vec![ProviderCapability::SourceRead],
        sink_declaration: None,
    });
    fixture.validate_response.valid = false;
    fixture.validate_response.diagnostics.push(AbiDiagnostic {
        severity: DiagnosticSeverity::Error,
        code: "secret_leak_fixture".to_string(),
        message: "credential secret-token payload https://example.test".to_string(),
        path: None,
    });

    let report = operator_status_report(&fixture);
    let json = operator_status_json(&report).expect("status serializes");
    let text = render_operator_status_text(&report);

    assert!(json.contains("redacted:blake3:"));
    assert!(text.contains("redacted:blake3:"));
    assert!(!json.contains("secret-token"));
    assert!(!json.contains("https://example.test"));
    assert!(!text.contains("secret-token"));
    assert!(!text.contains("https://example.test"));
}

#[test]
fn installed_provider_status_aggregates_present_host_state() {
    let manifest = good_manifest();
    let policy = HostPluginPolicy::declarative_only(default_sdk_limits());
    let report = installed_provider_status_report(InstalledPluginStatusInput {
        provider_name: TEST_PROVIDER_NAME.to_string(),
        provider_version: Some(TEST_PROVIDER_VERSION.to_string()),
        display_name: Some("Example provider".to_string()),
        manifest: Some(manifest),
        lockfile_state: installed_status_present_state("lockfile entry matched manifest"),
        host_policy: Some(policy),
        adapter_state: installed_status_present_state("adapter registered"),
        admission: installed_status_present_state("admitted by host policy"),
        last_receipt: Some(installed_status_receipt()),
        diagnostics: Vec::new(),
    });
    let json = installed_operator_status_json(&report).expect("installed status serializes");
    let text = render_installed_operator_status_text(&report);

    assert_eq!(report.provider.name, TEST_PROVIDER_NAME);
    assert_eq!(report.manifest_state.state, STATUS_PRESENT);
    assert_eq!(report.lockfile_state.state, STATUS_PRESENT);
    assert_eq!(report.policy_state.state, STATUS_PRESENT);
    assert_eq!(report.adapter_state.state, STATUS_PRESENT);
    assert_eq!(report.last_receipt.state, STATUS_PRESENT);
    assert_eq!(report.cache_state.state, STATUS_PRESENT);
    assert!(report.product_kind.is_some());
    assert!(json.contains("\"cache_state\""));
    assert!(text.contains(INSTALLED_STATUS_TEXT_HEADER));
}

#[test]
fn installed_provider_status_keeps_absent_state_explicit() {
    let report = installed_provider_absent_status(TEST_PROVIDER_NAME);
    let json = installed_operator_status_json(&report).expect("installed status serializes");

    assert_eq!(report.provider.name, TEST_PROVIDER_NAME);
    assert_eq!(report.manifest_state.state, STATUS_NOT_PROVIDED);
    assert_eq!(report.lockfile_state.state, STATUS_NOT_PROVIDED);
    assert_eq!(report.policy_state.state, STATUS_NOT_CONFIGURED);
    assert_eq!(report.adapter_state.state, STATUS_UNAVAILABLE);
    assert_eq!(report.admission.state, STATUS_NOT_CONFIGURED);
    assert_eq!(report.last_receipt.state, STATUS_NOT_PROVIDED);
    assert_eq!(report.cache_state.state, STATUS_NOT_PROVIDED);
    assert!(report.abi_version.is_none());
    assert!(json.contains("not_configured"));
}

fn installed_status_receipt() -> ExecutionReceipt {
    ExecutionReceipt {
        provider: TEST_PROVIDER_NAME.to_string(),
        provider_version: TEST_PROVIDER_VERSION.to_string(),
        abi_version: PLUGIN_ABI_VERSION.to_string(),
        operation: TEST_OPERATION_NAME.to_string(),
        mode: ExecutionMode::PlanLowered,
        product_kind: Some(seaglass_registry_model::ProductKind::DeclarativeTransformPlanProvider),
        artifact_fingerprint: Some("blake3:artifact".to_string()),
        manifest_fingerprint: Some("blake3:manifest".to_string()),
        policy_fingerprint: Some("blake3:policy".to_string()),
        runtime_budget_identity: Some("plugin-runtime-budget-policy:blake3:budget".to_string()),
        adapter_fingerprint: Some("blake3:adapter".to_string()),
        params_hash: "params".to_string(),
        input_schema_hash: Some("input-schema".to_string()),
        input_data_hash: Some("input-data".to_string()),
        plan_hash: Some("plan".to_string()),
        runner_hash: Some("runner".to_string()),
        output_schema_hash: Some("output-schema".to_string()),
        output_data_hash: Some("output-data".to_string()),
        capabilities_used: vec![ProviderCapability::PureTransformPlan],
        cache_decision: CacheDecision::Hit,
        cache_denial_reason: None,
        endpoint_ref: None,
        credential_ref_hash: None,
        idempotency_key: None,
        transaction_ref: None,
        status: ExecutionReceiptStatus::Succeeded,
        diagnostics: Vec::new(),
    }
}

fn good_fixture() -> PluginConformanceFixture {
    PluginConformanceFixture {
        manifest: good_manifest(),
        validate_response: validate_ok(TableSchema {
            fields: vec![FieldSchema {
                name: TEST_FIELD_NAME.to_string(),
                data_type: AbiDataType::Utf8,
                nullable: false,
            }],
        }),
        plan_response: PlanResponse {
            plan: Some(TransformPlan {
                steps: vec![TransformPlanStep {
                    id: TEST_STEP_ID.to_string(),
                    op: TransformPlanOp::RenameColumn {
                        from: TEST_FIELD_NAME.to_string(),
                        to: "new".to_string(),
                    },
                }],
                output_schema: TableSchemaRef::SameAsInput,
                required_capabilities: vec![ProviderCapability::PureTransformPlan],
            }),
            diagnostics: Vec::new(),
        },
    }
}

fn operation_identity() -> ProviderOperationId {
    ProviderOperationId::new(TEST_PROVIDER_NAME, TEST_OPERATION_NAME)
}

fn good_manifest() -> PluginManifest {
    let operation = same_schema_declarative_operation(
        TEST_OPERATION_NAME,
        vec![string_parameter("to", true).expect("valid parameter")],
    )
    .expect("valid operation");

    ManifestBuilder::declarative_provider(TEST_PROVIDER_NAME, TEST_PROVIDER_VERSION)
        .expect("valid provider")
        .display_name("Example provider")
        .description("SDK test provider")
        .operation(operation)
        .build()
}

fn assert_has_code(report: &PluginConformanceReport, code: &'static str) {
    assert!(
        report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == code),
        "missing diagnostic {code}: {report:?}"
    );
}

#[test]
fn sdk_public_reexports_accept_canonical_values() {
    let value = AbiValue::String("fixture".to_string());

    assert_eq!(value, AbiValue::String("fixture".to_string()));
}
