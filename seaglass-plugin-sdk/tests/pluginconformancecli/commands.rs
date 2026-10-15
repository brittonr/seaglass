#[test]
fn conformance_cli_authoring_commands_generate_validate_and_explain() {
    let init = std::process::Command::new(CLI_BINARY)
        .arg("init")
        .arg(PROVIDER_NAME)
        .output()
        .or_abort("init command should run");
    let fixture = std::process::Command::new(CLI_BINARY)
        .arg("fixture")
        .arg(PROVIDER_NAME)
        .output()
        .or_abort("fixture command should run");
    let explain = std::process::Command::new(CLI_BINARY)
        .arg("explain")
        .arg("invalid_plan_policy")
        .output()
        .or_abort("explain command should run");
    let schema = std::process::Command::new(CLI_BINARY)
        .arg("schema")
        .arg("inventory")
        .output()
        .or_abort("schema command should run");
    let fixture_json = stdout(&fixture);
    let fixture_path = write_raw_fixture(RawFixtureRequest {
        label: "sdk-generated",
        json: &fixture_json,
    });
    let validate = std::process::Command::new(CLI_BINARY)
        .arg("validate")
        .arg(&fixture_path)
        .output()
        .or_abort("validate command should run");

    assert!(init.status.success(), "init stderr: {}", stderr(&init));
    assert!(
        fixture.status.success(),
        "fixture stderr: {}",
        stderr(&fixture)
    );
    assert!(
        explain.status.success(),
        "explain stderr: {}",
        stderr(&explain)
    );
    assert!(
        schema.status.success(),
        "schema stderr: {}",
        stderr(&schema)
    );
    assert!(
        validate.status.success(),
        "validate stderr: {}",
        stderr(&validate)
    );
    assert!(stdout(&init).contains("seaglass.plugin-sdk.template.v1"));
    assert!(stdout(&fixture).contains(PROVIDER_NAME));
    assert!(stdout(&explain).contains("review requested capabilities"));
    assert!(stdout(&schema).contains("PureTransformPlan"));
    assert!(stdout(&validate).contains("\"installable\": true"));
}

#[test]
fn conformance_cli_authoring_commands_reject_unknown_diagnostic_and_empty_provider() {
    let unknown = std::process::Command::new(CLI_BINARY)
        .arg("explain")
        .arg("not_a_real_code")
        .output()
        .or_abort("explain command should run");
    let empty_provider = std::process::Command::new(CLI_BINARY)
        .arg("fixture")
        .arg("")
        .output()
        .or_abort("fixture command should run");

    assert!(!unknown.status.success());
    assert!(stdout(&unknown).contains("\"known\": false"));
    assert!(!empty_provider.status.success());
    assert!(stderr(&empty_provider).contains("provider_name"));
}

#[test]
fn conformance_cli_inspects_and_accepts_valid_fixture() {
    let fixture_path = write_fixture("valid", good_fixture());

    let inspect = std::process::Command::new(CLI_BINARY)
        .arg("inspect")
        .arg(&fixture_path)
        .output()
        .or_abort("inspect command should run");
    let conformance = std::process::Command::new(CLI_BINARY)
        .arg("conformance")
        .arg(&fixture_path)
        .output()
        .or_abort("conformance command should run");

    assert!(
        inspect.status.success(),
        "inspect stderr: {}",
        stderr(&inspect)
    );
    assert!(
        conformance.status.success(),
        "conformance stderr: {}",
        stderr(&conformance)
    );
    assert!(stdout(&inspect).contains(PROVIDER_NAME));
    assert!(stdout(&conformance).contains("\"installable\": true"));
}

#[test]
fn conformance_cli_rejects_capability_escalating_fixture() {
    let fixture_path = write_fixture("denied-capability", capability_escalating_fixture());

    let output = std::process::Command::new(CLI_BINARY)
        .arg("conformance")
        .arg(&fixture_path)
        .output()
        .or_abort("conformance command should run");

    assert!(!output.status.success());
    assert!(stdout(&output).contains("denied_manifest_capability"));
    assert!(stdout(&output).contains("policy"));
}

#[test]
fn conformance_cli_emits_stable_json_diagnostics_snapshot() {
    let fixture_path = write_fixture("denied-json", capability_escalating_fixture());

    let output = std::process::Command::new(CLI_BINARY)
        .arg("conformance")
        .arg(&fixture_path)
        .output()
        .or_abort("conformance command should run");

    assert!(!output.status.success());
    assert_eq!(stdout(&output).trim(), DENIED_CAPABILITY_JSON);
}

#[test]
fn conformance_cli_rejects_malformed_fixture() {
    let fixture_path = write_raw_fixture(RawFixtureRequest {
        label: "malformed",
        json: "{",
    });

    let output = std::process::Command::new(CLI_BINARY)
        .arg("conformance")
        .arg(&fixture_path)
        .output()
        .or_abort("conformance command should run");

    assert!(!output.status.success());
    assert!(stderr(&output).contains("decode"));
}

#[test]
fn conformance_cli_rejects_over_limit_fixture() {
    let mut fixture = good_fixture();
    fixture.plan_response.plan = Some(over_limit_plan());
    let fixture_path = write_fixture("over-limit", fixture);

    let output = std::process::Command::new(CLI_BINARY)
        .arg("conformance")
        .arg(&fixture_path)
        .output()
        .or_abort("conformance command should run");

    assert!(!output.status.success());
    assert!(stdout(&output).contains("invalid_plan_bounds"));
    assert!(stdout(&output).contains("planning"));
}
