use super::*;
use std::os::unix::fs::PermissionsExt;

#[test]
fn lists_profiles_in_sorted_order() {
    let temp = fixture_repo();
    let outcome = run(temp.path(), &["--list".to_string()]).expect("list");

    let Outcome::Listed(lines) = outcome else {
        panic!("expected list");
    };
    assert!(lines.first().unwrap().starts_with("browser-matrix:"));
    assert!(lines
        .iter()
        .any(|line| line == "public-production: unsupported-fail-closed (public-production-sla)"));
}

#[test]
fn accepts_default_local_without_running_release_rail() {
    let temp = fixture_repo();
    let outcome = run(temp.path(), &[]).expect("default local");

    assert_eq!(
        outcome,
        Outcome::Supported {
            name: "default-local".to_string(),
            status: "supported".to_string()
        }
    );
}

#[test]
fn rejects_unknown() {
    let temp = fixture_repo();
    let error = run(
        temp.path(),
        &["--profile".to_string(), "missing".to_string()],
    )
    .expect_err("unknown profile");

    assert!(error.to_string().contains("unknown readiness profile"));
}

#[test]
fn reports_unsupported_fail_closed() {
    let temp = fixture_repo();
    let outcome = run(
        temp.path(),
        &["--profile".to_string(), "public-production".to_string()],
    )
    .expect("unsupported outcome");

    assert_eq!(
        outcome,
        Outcome::UnsupportedFailClosed {
            name: "public-production".to_string()
        }
    );
}

#[test]
fn rejects_supported_without_gate() {
    let temp = fixture_repo_with_manifest(manifest_json("null"));
    let error = run(temp.path(), &[]).expect_err("missing gate");

    assert!(error
        .to_string()
        .contains("supported profile default-local must cite an executable gate"));
}

#[test]
fn rejects_optional_supported_without_classification() {
    let manifest =
        manifest_json("\"scripts/gate.sh\"").replace("\"classification\":\"promotion-gated\",", "");
    let temp = fixture_repo_with_manifest(manifest);

    let error = run(temp.path(), &[]).expect_err("missing classification");

    assert!(error
        .to_string()
        .contains("must declare scheduled, promotion-gated, or manual classification"));
}

#[test]
fn rejects_optional_supported_without_freshness_policy() {
    let manifest =
        manifest_json("\"scripts/gate.sh\"").replace("\"evidence_freshness\":\"P30D\",", "");
    let temp = fixture_repo_with_manifest(manifest);

    let error = run(temp.path(), &[]).expect_err("missing freshness");

    assert!(error
        .to_string()
        .contains("must declare evidence freshness P30D"));
}

#[test]
fn rejects_missing_vm_evidence_env_before_gate_run() {
    let temp = fixture_repo();
    let error = run(
        temp.path(),
        &["--profile".to_string(), "vm-app-matrix".to_string()],
    )
    .expect_err("missing vm evidence");

    assert!(error
        .to_string()
        .contains("SEAGLASS_VM_APP_EVIDENCE_DIR"));
}

#[test]
fn rejects_typed_profile_missing_required_rails() {
    let temp = fixture_repo_with_typed_profiles(typed_profile_missing_required_rails());
    let error = run(temp.path(), &[]).expect_err("missing typed required rails");

    assert!(error.to_string().contains("required_rails"));
    assert!(error.to_string().contains("local"));
}

#[test]
fn rejects_typed_profile_live_substitution() {
    let temp = fixture_repo_with_typed_profiles(typed_profile_live_substitution());
    let error = run(temp.path(), &[]).expect_err("live substitution");

    assert!(error.to_string().contains("dogfood"));
    assert!(error.to_string().contains("live-external"));
}

#[test]
fn rejects_typed_profile_missing_failure_handoff() {
    // The shared contract requires `failure_handoff`, and `decode_export`
    // deliberately redacts serde/contract detail so evaluated values cannot
    // leak, so the failure surfaces as a fail-closed projection error rather
    // than a field name.
    let temp = fixture_repo_with_typed_profiles(typed_profile_missing_failure_handoff());
    let error = run(temp.path(), &[]).expect_err("missing failure handoff");

    assert!(error.to_string().contains("readiness-profiles.ncl"));
    assert!(error.to_string().contains("invalid typed Nickel projection"));
}

#[test]
fn negative_readiness_profile_fixtures_fail_closed() {
    let root = project_root();
    let cases = [
        (
            "docs/fixtures/readiness-profiles/negative/missing-rails.ncl",
            "required_rails",
        ),
        (
            "docs/fixtures/readiness-profiles/negative/conflicting-default-local.ncl",
            "default-local",
        ),
        (
            "docs/fixtures/readiness-profiles/negative/live-substitution.ncl",
            "dogfood",
        ),
        (
            "docs/fixtures/readiness-profiles/negative/missing-failure-handoff.ncl",
            "failure_handoff",
        ),
    ];

    for (relative, expected) in cases {
        let path = root.join(relative);
        let diagnostic = evaluate_typed_profile_fixture(&path);
        assert!(
            diagnostic.contains(expected),
            "{} did not contain {expected}: {diagnostic}",
            path.display()
        );
    }
}

#[test]
fn rejects_bad_usage() {
    assert!(matches!(
        super::parse_args(&["--profile".to_string()]),
        Err(Error::Usage)
    ));
    assert!(matches!(
        super::parse_args(&["--bad".to_string()]),
        Err(Error::Usage)
    ));
}

fn fixture_repo() -> tempfile::TempDir {
    fixture_repo_with_manifest(manifest_json("\"scripts/gate.sh\""))
}

fn fixture_repo_with_manifest(manifest: String) -> tempfile::TempDir {
    fixture_repo_with_manifest_and_typed_profiles(manifest, typed_profiles_ncl())
}

fn fixture_repo_with_typed_profiles(typed_profiles: String) -> tempfile::TempDir {
    fixture_repo_with_manifest_and_typed_profiles(
        manifest_json("\"scripts/gate.sh\""),
        typed_profiles,
    )
}

fn fixture_repo_with_manifest_and_typed_profiles(
    manifest: String,
    typed_profiles: String,
) -> tempfile::TempDir {
    let temp = tempfile::tempdir().expect("tempdir");
    write_file(temp.path(), MANIFEST_PATH, &manifest);
    write_file(temp.path(), TYPED_PROFILE_PATH, &typed_profiles);
    write_file(temp.path(), SUPPORT_PATH, support_doc());
    write_executable(
        temp.path(),
        "scripts/gate.sh",
        "#!/usr/bin/env bash\nexit 0\n",
    );
    write_executable(
        temp.path(),
        "scripts/blocker.sh",
        "#!/usr/bin/env bash\nexit 127\n",
    );
    temp
}

fn manifest_json(default_gate: &str) -> String {
    format!(
        r#"{{
  "profiles": {{
    "default-local": {{"status":"supported","required_by_default":true,"surfaces":["headless"],"gate":{default_gate}}},
    "optional-expensive": {{"status":"supported","required_by_default":false,"classification":"promotion-gated","owner":"seaglass maintainers","rationale":"test optional profile","evidence_freshness":"P30D","surfaces":["optional"],"gate":"scripts/gate.sh"}},
    "browser-matrix": {{"status":"supported","required_by_default":false,"classification":"promotion-gated","owner":"seaglass maintainers","rationale":"test optional profile","evidence_freshness":"P30D","surfaces":["browser"],"gate":"scripts/gate.sh"}},
    "browser-visual-editor": {{"status":"supported","required_by_default":false,"classification":"promotion-gated","owner":"seaglass maintainers","rationale":"test optional profile","evidence_freshness":"P30D","surfaces":["visual"],"gate":"scripts/gate.sh"}},
    "vm-app-matrix": {{"status":"supported","required_by_default":false,"classification":"promotion-gated","owner":"seaglass maintainers","rationale":"test optional profile","evidence_freshness":"P30D","surfaces":["vm"],"gate":"scripts/gate.sh"}},
    "file-format-matrix": {{"status":"supported","required_by_default":false,"classification":"promotion-gated","owner":"seaglass maintainers","rationale":"test optional profile","evidence_freshness":"P30D","surfaces":["file"],"gate":"scripts/gate.sh"}},
    "cache-regression": {{"status":"supported","required_by_default":false,"classification":"promotion-gated","owner":"seaglass maintainers","rationale":"test optional profile","evidence_freshness":"P30D","surfaces":["cache"],"gate":"scripts/gate.sh"}},
    "native-cli-subcommands": {{"status":"supported","required_by_default":false,"classification":"promotion-gated","owner":"seaglass maintainers","rationale":"test optional profile","evidence_freshness":"P30D","surfaces":["native-cli"],"gate":"scripts/gate.sh"}},
    "native-rpc": {{"status":"supported","required_by_default":false,"classification":"promotion-gated","owner":"seaglass maintainers","rationale":"test optional profile","evidence_freshness":"P30D","surfaces":["native-rpc"],"gate":"scripts/gate.sh"}},
    "p2p-networking": {{"status":"supported","required_by_default":false,"classification":"promotion-gated","owner":"seaglass maintainers","rationale":"test optional profile","evidence_freshness":"P30D","surfaces":["p2p"],"gate":"scripts/gate.sh"}},
    "public-production": {{"status":"unsupported-fail-closed","required_by_default":false,"surfaces":["public-production-sla"],"gate":null,"blocker_gate":"scripts/blocker.sh"}}
  }},
  "support_claim_rules": {{
    "supported_requires_executable_gate_or_archived_evidence": true,
    "unsupported_profiles_must_fail_closed": true,
    "blocked_profiles_must_not_pass_as_promotion_evidence": true,
    "public_production_must_not_be_inferred_from_dogfood": true
  }}
}}"#
    )
}

fn typed_profiles_ncl() -> String {
    r#"let profile = fun p_name p_environment p_default_local p_required_rails p_optional_rails p_gate_classes p_evidence_roots p_exclusions p_failure_handoff p_live_connector_scope p_release_handoff => {
  name = p_name,
  purpose = "%{p_name} readiness profile",
  environment = p_environment,
  default_local = p_default_local,
  required_rails = p_required_rails,
  optional_rails = p_optional_rails,
  gate_classes = p_gate_classes,
  evidence_roots = p_evidence_roots,
  exclusions = p_exclusions,
  failure_handoff = p_failure_handoff,
  live_connector_scope = p_live_connector_scope,
  release_handoff = p_release_handoff,
} in
{
  profiles = [
    profile "local" "local" true ["local-rail"] [] ["metadata"] ["target/local"] ["public-production"] "local handoff" [] false,
    profile "ci" "ci" false ["ci-rail"] [] ["metadata"] ["target/ci"] ["public-production"] "ci handoff" [] false,
    profile "browser-e2e" "browser" false ["browser-rail"] [] ["browser"] ["target/browser"] ["public-production"] "browser handoff" [] false,
    profile "visual-regression" "browser" false ["visual-rail"] [] ["visual"] ["target/visual"] ["public-production"] "visual handoff" [] false,
    profile "live-external" "live-external" false ["live-rail"] [] ["live"] ["evidence/live-external"] ["public-production"] "live handoff" ["postgres", "postgres-rust-adapter", "s3", "http-webhook"] false,
    profile "offline" "offline" false ["offline-rail"] [] ["offline"] ["target/offline"] ["public-production"] "offline handoff" [] false,
    profile "release" "release" false ["release-rail"] [] ["release"] ["evidence/final"] ["public-production"] "release handoff" [] true,
  ],
}"#
    .to_string()
}

fn typed_profile_missing_required_rails() -> String {
    r#"{
  profiles = [{
    name = "local",
    purpose = "bad local profile",
    environment = "local",
    default_local = true,
    required_rails = [],
    optional_rails = [],
    gate_classes = ["metadata"],
    evidence_roots = ["target/local"],
    exclusions = ["public-production"],
    failure_handoff = "local handoff",
    live_connector_scope = [],
    release_handoff = false,
  }],
}"#
    .to_string()
}

fn typed_profile_live_substitution() -> String {
    r#"{
  profiles = [{
    name = "live-external",
    purpose = "bad live profile",
    environment = "live-external",
    default_local = false,
    required_rails = ["live-rail"],
    optional_rails = [],
    gate_classes = ["live"],
    evidence_roots = ["evidence/dogfood-live"],
    exclusions = ["public-production"],
    failure_handoff = "live handoff",
    live_connector_scope = ["postgres", "postgres-rust-adapter", "s3", "http-webhook"],
    release_handoff = false,
  }],
}"#
    .to_string()
}

fn typed_profile_missing_failure_handoff() -> String {
    r#"{
  profiles = [{
    name = "release",
    purpose = "bad release profile",
    environment = "release",
    default_local = false,
    required_rails = ["release-rail"],
    optional_rails = [],
    gate_classes = ["release"],
    evidence_roots = ["evidence/final"],
    exclusions = ["public-production"],
    live_connector_scope = [],
    release_handoff = true,
  }],
}"#
    .to_string()
}

fn project_root() -> std::path::PathBuf {
    let mut root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    root.pop();
    root
}

fn evaluate_typed_profile_fixture(path: &std::path::Path) -> String {
    match seaglass_nickel_eval::evaluate_file::<TypedProfileSet>(path) {
        Ok(profile_set) => match super::rules::typed_profiles(&profile_set) {
            Ok(()) => "unexpected pass".to_string(),
            Err(error) => error.to_string(),
        },
        Err(error) => error.to_string(),
    }
}

fn support_doc() -> &'static str {
    "Booted VM/app matrix\nBrowser visual editor beyond the shared dogfood fixture\nAdditional file formats beyond the receipt fixture CSV path\nCache acceleration and skip-unchanged optimization\nNative CLI subcommands other than the `seaglass-run` dogfood path\nNative daemon, MCP/native bridge, and agent-session RPC local lifecycle\nBroad P2P/relay networking deployment surfaces\nPublic production deployment/SLA/customer release\ndocs/dogfood-readiness-profiles.json\npublic-production` profile remains `unsupported-fail-closed`\np2p-networking` profile is supported only for the bounded\n"
}

fn write_file(root: &std::path::Path, relative: &str, content: impl AsRef<str>) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
    std::fs::write(path, content.as_ref()).expect("write");
}

fn write_executable(root: &std::path::Path, relative: &str, content: impl AsRef<str>) {
    let path = root.join(relative);
    write_file(root, relative, content.as_ref());
    let mut permissions = std::fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions).expect("chmod");
}
