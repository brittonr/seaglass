#[test]
fn conformance_cli_reports_status_json_for_valid_fixture() {
    let fixture_path = write_fixture("status-json", good_fixture());

    let output = std::process::Command::new(CLI_BINARY)
        .arg("status")
        .arg(&fixture_path)
        .output()
        .or_abort("status command should run");

    let stdout = stdout(&output);
    assert!(
        output.status.success(),
        "status stderr: {}",
        stderr(&output)
    );
    assert!(stdout.contains("\"manifest_state\""));
    assert!(stdout.contains("\"lockfile_state\""));
    assert!(stdout.contains("\"capability_groups\""));
    assert!(stdout.contains("plugin-status-policy:blake3:"));
    assert!(stdout.contains("\"state\": \"accepted\""));
}

#[test]
fn conformance_cli_reports_status_text_for_valid_fixture() {
    let fixture_path = write_fixture("status-text", good_fixture());

    let output = std::process::Command::new(CLI_BINARY)
        .arg("status-text")
        .arg(&fixture_path)
        .output()
        .or_abort("status text command should run");

    let stdout = stdout(&output);
    assert!(
        output.status.success(),
        "status stderr: {}",
        stderr(&output)
    );
    assert!(stdout.contains("Plugin status"));
    assert!(stdout.contains(PROVIDER_NAME));
    assert!(stdout.contains("capability_groups"));
}

#[test]
fn conformance_cli_reports_installed_status_without_fixture() {
    let output = std::process::Command::new(CLI_BINARY)
        .arg("installed-status")
        .arg(PROVIDER_NAME)
        .output()
        .or_abort("installed status command should run");

    let stdout = stdout(&output);
    assert!(
        output.status.success(),
        "installed status stderr: {}",
        stderr(&output)
    );
    assert!(stdout.contains("\"provider\""));
    assert!(stdout.contains(PROVIDER_NAME));
    assert!(stdout.contains("\"manifest_state\""));
    assert!(stdout.contains("not_provided"));
    assert!(stdout.contains("\"adapter_state\""));
}

#[test]
fn conformance_cli_reports_installed_status_text_without_fixture() {
    let output = std::process::Command::new(CLI_BINARY)
        .arg("installed-status-text")
        .arg(PROVIDER_NAME)
        .output()
        .or_abort("installed status text command should run");

    let stdout = stdout(&output);
    assert!(
        output.status.success(),
        "installed status text stderr: {}",
        stderr(&output)
    );
    assert!(stdout.contains("Installed plugin status"));
    assert!(stdout.contains(PROVIDER_NAME));
    assert!(stdout.contains("manifest: not_provided"));
}

#[test]
fn conformance_cli_rejects_installed_status_without_provider() {
    let output = std::process::Command::new(CLI_BINARY)
        .arg("installed-status")
        .output()
        .or_abort("installed status command should run");

    assert!(!output.status.success());
    assert!(stderr(&output).contains("installed-status"));
}
