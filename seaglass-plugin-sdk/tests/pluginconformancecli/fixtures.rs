fn capability_escalating_fixture() -> seaglass_plugin_sdk::PluginConformanceFixture {
    let mut fixture = good_fixture();
    fixture
        .manifest
        .provider
        .capabilities
        .push(seaglass_plugin_sdk::ProviderCapability::Network);
    fixture
}

fn over_limit_plan() -> seaglass_plugin_sdk::TransformPlan {
    let mut steps = Vec::with_capacity(OVER_LIMIT_PLAN_STEP_COUNT);
    for index in 0..OVER_LIMIT_PLAN_STEP_COUNT {
        steps.push(
            seaglass_plugin_sdk::add_literal_column_step(
                &format!("literal-step-{index}"),
                &format!("greeting_{index}"),
                seaglass_plugin_sdk::AbiValue::String("hello".to_string()),
            )
            .or_abort("generated literal step builds"),
        );
    }
    seaglass_plugin_sdk::declarative_plan(steps)
}

fn good_fixture() -> seaglass_plugin_sdk::PluginConformanceFixture {
    let schema = seaglass_plugin_sdk::TableSchema {
        fields: vec![seaglass_plugin_sdk::FieldSchema {
            name: INPUT_FIELD.to_string(),
            data_type: seaglass_plugin_sdk::AbiDataType::Utf8,
            nullable: false,
        }],
    };
    let operation = seaglass_plugin_sdk::OperationMetadataBuilder::same_schema(OPERATION_NAME)
        .or_abort("operation builder starts")
        .parameter(
            seaglass_plugin_sdk::string_parameter("value", true).or_abort("parameter builds"),
        )
        .build()
        .or_abort("operation builds");
    let plan = seaglass_plugin_sdk::declarative_plan(vec![
        seaglass_plugin_sdk::add_literal_column_step(
            "literal-step",
            "greeting",
            seaglass_plugin_sdk::AbiValue::String("hello".to_string()),
        )
        .or_abort("literal step builds"),
    ]);

    let fixture = seaglass_plugin_sdk::PluginConformanceFixture {
        manifest: seaglass_plugin_sdk::ManifestBuilder::declarative_provider(
            PROVIDER_NAME,
            PROVIDER_VERSION,
        )
        .or_abort("provider builds")
        .operation(operation)
        .build(),
        validate_response: seaglass_plugin_sdk::validate_ok(schema),
        plan_response: seaglass_plugin_sdk::PlanResponse {
            plan: Some(TransformPlanWithSameSchema::into_plan(plan)),
            diagnostics: Vec::new(),
        },
    };
    debug_assert_eq!(fixture.manifest.provider.name, PROVIDER_NAME);
    debug_assert!(fixture.plan_response.plan.is_some());
    fixture
}

struct TransformPlanWithSameSchema;

impl TransformPlanWithSameSchema {
    fn into_plan(
        mut plan: seaglass_plugin_sdk::TransformPlan,
    ) -> seaglass_plugin_sdk::TransformPlan {
        plan.output_schema = seaglass_plugin_sdk::TableSchemaRef::SameAsInput;
        plan
    }
}

struct RawFixtureRequest<'a> {
    label: &'a str,
    json: &'a str,
}

fn write_fixture(
    label: &str,
    fixture: seaglass_plugin_sdk::PluginConformanceFixture,
) -> std::path::PathBuf {
    let json = seaglass_plugin_sdk::fixture_json(&fixture).or_abort("fixture serializes");
    write_raw_fixture(RawFixtureRequest { label, json: &json })
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambient_env,
        reason = "the integration-test shell owns temporary directory selection"
    )
)]
fn write_raw_fixture(request: RawFixtureRequest<'_>) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "seaglass-plugin-conformance-{}-{}.json",
        request.label,
        std::process::id()
    ));
    std::fs::write(&path, request.json).or_abort("fixture writes");
    path
}

fn stdout(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}
