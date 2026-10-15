use super::*;
const TEST_FIELD_NAME: &str = "old";
const TEST_PROVIDER_NAME: &str = "example-provider";
const TEST_PROVIDER_VERSION: &str = "0.1.0";
const TEST_OPERATION_NAME: &str = "rename_column";
const TEST_STEP_ID: &str = "step-1";

#[test]
fn sdk_reexports_canonical_abi_version_and_builds_manifest() {
    let manifest = good_manifest();

    assert_eq!(SDK_ABI_VERSION, PLUGIN_ABI_VERSION);
    assert_eq!(manifest.abi_version, PLUGIN_ABI_VERSION);
    assert_eq!(manifest.provider.name, TEST_PROVIDER_NAME);
    assert_eq!(manifest.operations.len(), 1);
}

#[test]
fn sdk_builders_reject_empty_names() {
    let provider_error = ManifestBuilder::declarative_provider("", TEST_PROVIDER_VERSION)
        .expect_err("empty provider name must fail");
    let operation_error = same_schema_declarative_operation("", Vec::new())
        .expect_err("empty operation name must fail");
    let parameter_error = string_parameter("", true).expect_err("empty parameter name must fail");

    assert_eq!(provider_error.field, "provider_name");
    assert_eq!(operation_error.field, "operation_name");
    assert_eq!(parameter_error.field, "parameter_name");
}

#[test]
fn sdk_authoring_helpers_generate_valid_scaffold_fixture_and_schema_inventory() {
    let scaffold = sdk_authoring_scaffold(TEST_PROVIDER_NAME).expect("scaffold builds");
    let report = evaluate_conformance(&scaffold.fixture, &default_declarative_conformance_policy());
    let inventory = sdk_authoring_schema_inventory();
    let status = render_sdk_authoring_status(TEST_PROVIDER_NAME).expect("status renders");
    let template = inventory
        .manifest_fields
        .iter()
        .chain(inventory.fixture_fields.iter())
        .chain(inventory.capability_names.iter())
        .chain(inventory.diagnostic_codes.iter())
        .chain(inventory.commands.iter())
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    let drift = validate_sdk_template_drift(&template);

    assert_eq!(scaffold.template_version, SDK_AUTHORING_TEMPLATE_VERSION);
    assert_eq!(scaffold.manifest.provider.name, TEST_PROVIDER_NAME);
    assert!(report.installable);
    assert!(
        inventory
            .manifest_fields
            .contains(&"abi_version".to_string())
    );
    assert!(
        inventory
            .capability_names
            .contains(&"PureTransformPlan".to_string())
    );
    assert!(status.contains(STATUS_TEXT_HEADER));
    assert!(drift.valid);
}

#[test]
fn sdk_authoring_helpers_reject_empty_provider_and_report_template_drift() {
    let scaffold = sdk_authoring_scaffold("");
    let explanation = explain_sdk_diagnostic("invalid_plan_policy");
    let unknown = explain_sdk_diagnostic("not_a_real_code");
    let drift = validate_sdk_template_drift("manifest only");

    assert!(scaffold.is_err());
    assert!(explanation.known);
    assert_eq!(explanation.layer, "planning");
    assert!(!unknown.known);
    assert_eq!(unknown.layer, "unknown");
    assert!(!drift.valid);
    assert!(
        drift
            .missing_tokens
            .iter()
            .any(|token| token == "PureTransformPlan")
    );
}

#[test]
fn expanded_sdk_builders_create_schema_plan_and_fixture_json() {
    let schema = TableSchemaBuilder::new()
        .field(TEST_FIELD_NAME, AbiDataType::Utf8, false)
        .expect("valid schema field")
        .build()
        .expect("schema is within limits");
    let operation = OperationMetadataBuilder::same_schema(TEST_OPERATION_NAME)
        .expect("operation builder starts")
        .parameter(string_parameter("to", true).expect("valid parameter"))
        .build()
        .expect("operation is within limits");
    let plan = declarative_plan(vec![
        project_step(
            "project-step",
            vec![PlanExpression {
                output_name: "projected".to_string(),
                expression: TEST_FIELD_NAME.to_string(),
            }],
        )
        .expect("project step builds"),
        add_literal_column_step(
            "literal-step",
            "added",
            AbiValue::String("value".to_string()),
        )
        .expect("literal step builds"),
    ]);
    let fixture = PluginConformanceFixture {
        manifest: ManifestBuilder::declarative_provider(TEST_PROVIDER_NAME, TEST_PROVIDER_VERSION)
            .expect("provider builds")
            .operation(operation)
            .build(),
        validate_response: ValidateResponseBuilder::valid(schema.clone()).build(),
        plan_response: PlanResponseBuilder::plan(plan.clone()).build(),
    };
    let policy = DeclarativePluginRuntimePolicy::default_declarative(default_sdk_limits());
    let lowered = validate_and_lower_declarative_plan_with_schema(&plan, &policy, &schema)
        .expect("SDK-built plan lowers");
    let json = fixture_json(&fixture).expect("fixture serializes");
    let inspect = inspect_fixture(&fixture);

    assert_eq!(
        operation_identity().canonical_name(),
        "example-provider/rename_column"
    );
    assert_eq!(lowered.steps.len(), 2);
    assert!(json.contains(TEST_PROVIDER_NAME));
    assert_eq!(inspect.provider.name, TEST_PROVIDER_NAME);
    assert_eq!(inspect.capabilities.len(), 1);
    assert_eq!(inspect.operations.len(), 1);
    assert_eq!(inspect.operations[0].name, TEST_OPERATION_NAME);
    assert_eq!(
        inspect.requested_capabilities,
        vec![ProviderCapability::PureTransformPlan]
    );
}

#[test]
fn expanded_sdk_builders_reject_over_limit_shapes() {
    let mut operation_builder =
        OperationMetadataBuilder::same_schema("too_many").expect("operation builder starts");
    for index in 0..=DEFAULT_MAX_PARAMETERS {
        operation_builder = operation_builder.parameter(
            string_parameter(&format!("param_{index}"), true)
                .expect("generated parameter name is valid"),
        );
    }
    let operation_error = operation_builder
        .build()
        .expect_err("over-limit parameter schema must fail");

    let mut schema_builder = TableSchemaBuilder::new();
    for index in 0..=DEFAULT_MAX_PARAMETERS {
        schema_builder = schema_builder
            .field(&format!("field_{index}"), AbiDataType::Utf8, false)
            .expect("generated field name is valid");
    }
    let schema_error = schema_builder
        .build()
        .expect_err("over-limit schema must fail");

    assert_eq!(operation_error.field, "parameter_schema");
    assert_eq!(schema_error.field, "table_schema");
}

#[test]
fn conformance_accepts_good_declarative_provider_fixture() {
    let fixture = good_fixture();
    let policy = default_declarative_conformance_policy();

    let report = evaluate_conformance(&fixture, &policy);

    assert!(report.installable, "unexpected diagnostics: {report:?}");
    assert!(report.diagnostics.is_empty());
}

#[test]
fn conformance_rejects_malformed_and_future_abi_versions() {
    let policy = default_declarative_conformance_policy();
    let mut malformed = good_fixture();
    malformed.manifest.abi_version = "wrong-abi".to_string();
    let mut future = good_fixture();
    future.manifest.abi_version = "seaglass.plugin-abi.v2".to_string();

    let malformed_report = evaluate_conformance(&malformed, &policy);
    let future_report = evaluate_conformance(&future, &policy);

    assert!(!malformed_report.installable);
    assert!(!future_report.installable);
    assert_has_code(&malformed_report, "abi_version_malformed");
    assert_has_code(&future_report, "abi_version_future_unknown");
}

#[test]
fn conformance_warns_for_deprecated_abi_versions() {
    let mut fixture = good_fixture();
    fixture.manifest.abi_version = DEPRECATED_PLUGIN_ABI_VERSION.to_string();
    let policy = default_declarative_conformance_policy();

    let report = evaluate_conformance(&fixture, &policy);

    assert!(report.installable);
    assert_has_code(&report, "abi_version_deprecated");
}

#[test]
fn conformance_rejects_missing_manifest_fields() {
    let mut fixture = good_fixture();
    fixture.manifest.provider.name = String::new();
    let policy = default_declarative_conformance_policy();

    let report = evaluate_conformance(&fixture, &policy);

    assert!(!report.installable);
    assert_has_code(&report, "invalid_manifest");
}

#[test]
fn conformance_rejects_denied_capability() {
    let mut fixture = good_fixture();
    fixture
        .manifest
        .provider
        .capabilities
        .push(ProviderCapability::Network);
    let policy = default_declarative_conformance_policy();

    let report = evaluate_conformance(&fixture, &policy);

    assert!(!report.installable);
    assert_has_code(&report, "denied_manifest_capability");
}

#[test]
fn layered_conformance_report_groups_json_diagnostics_by_layer() {
    let mut fixture = good_fixture();
    fixture.manifest.abi_version = "wrong-abi".to_string();
    fixture
        .manifest
        .provider
        .capabilities
        .push(ProviderCapability::Network);
    let policy = default_declarative_conformance_policy();
    let report = evaluate_conformance(&fixture, &policy);

    let layered = layer_conformance_report(&report);
    let json = serde_json::to_string(&layered).expect("layered report serializes");

    assert!(!layered.installable);
    assert!(layered.layers.iter().any(|layer| layer.layer == "manifest"));
    assert!(layered.layers.iter().any(|layer| layer.layer == "policy"));
    assert!(json.contains("abi_version_malformed"));
    assert!(json.contains("denied_manifest_capability"));
}
