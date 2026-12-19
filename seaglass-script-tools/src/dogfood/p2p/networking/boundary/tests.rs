use super::*;

#[test]
fn accepts_complete_supported_bounded_fixture() {
    let temp = fixture_repo();

    let check_result = check(temp.path()).expect("boundary ok");

    assert_eq!(
        check_result.evidence_family_count,
        REQUIRED_EVIDENCE_FAMILY_IDS.len()
    );
    assert_eq!(check_result.blocker_count, REQUIRED_BLOCKERS.len());
}

#[test]
fn rejects_required_by_default_profile() {
    let temp = fixture_repo();
    let manifest_path = temp.path().join(PROFILE_MANIFEST);
    let manifest = std::fs::read_to_string(&manifest_path).unwrap().replace(
        r#""required_by_default": false"#,
        r#""required_by_default": true"#,
    );
    std::fs::write(manifest_path, manifest).unwrap();

    let error = check(temp.path()).expect_err("default required");

    assert!(error
        .to_string()
        .contains("must not be required by default"));
}

#[test]
fn rejects_missing_adjacent_blocker() {
    let temp = fixture_repo();
    let checklist_path = temp.path().join(CHECKLIST_JSON);
    let checklist = std::fs::read_to_string(&checklist_path)
        .unwrap()
        .replace(r#", "public-production""#, "");
    std::fs::write(checklist_path, checklist).unwrap();

    let error = check(temp.path()).expect_err("missing blocker");

    assert!(error
        .to_string()
        .contains("must name every adjacent profile"));
}

#[test]
fn rejects_not_ready_evidence_family() {
    let temp = fixture_repo();
    let checklist_path = temp.path().join(CHECKLIST_JSON);
    let checklist = std::fs::read_to_string(&checklist_path).unwrap().replacen(
        r#""status": "ready""#,
        r#""status": "not-ready""#,
        2,
    );
    std::fs::write(checklist_path, checklist).unwrap();

    let error = check(temp.path()).expect_err("family not ready");

    assert!(error
        .to_string()
        .contains("evidence family must be ready after promotion"));
}

const RELEASE_RAIL_SOURCE_FILE: &str =
    "seaglass-script-tools/src/dogfood/release/readiness/commands.rs";

#[test]
fn rejects_release_rail_without_profile_delegation() {
    let temp = fixture_repo();
    std::fs::write(
            temp.path().join(RELEASE_RAIL_SOURCE_FILE),
            "const SUMMARY_SCOPE: &str = \"internal dogfood readiness only; not public production readiness\"; p2p\n",
        )
        .unwrap();

    let error = check(temp.path()).expect_err("no delegation");

    assert!(error
        .to_string()
        .contains("generic readiness profile delegation"));
}

fn fixture_repo() -> tempfile::TempDir {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let temp = tempfile::tempdir().expect("tempdir");
    write_file(temp.path(), PROFILE_MANIFEST, profile_manifest());
    write_file(temp.path(), CHECKLIST_JSON, checklist_json());
    write_file(
        temp.path(),
        CHECKLIST_DOC,
        format!("P2P {TARGET_BOUNDARY}\n"),
    );
    write_file(
        temp.path(),
        RELEASE_READINESS_DOC,
        format!(
            "P2P {TARGET_BOUNDARY} {CHECKLIST_DOC} {CHECKLIST_JSON} {HARNESS_GATE} {CAPTURE_GATE}\n"
        ),
    );
    write_file(
        temp.path(),
        SUPPORTED_SURFACE_DOC,
        format!(
            "P2P {TARGET_BOUNDARY} {CHECKLIST_DOC} {CHECKLIST_JSON} {HARNESS_GATE} {CAPTURE_GATE}\nNative daemon, MCP/native bridge, and agent-session RPC local lifecycle\nBroad P2P/relay networking deployment surfaces\n"
        ),
    );
    write_file(
        temp.path(),
        RELEASE_RAIL_LAUNCHER,
        "#!/usr/bin/env bash\n# compatibility launcher for p2p boundary\n",
    );
    write_file(
        temp.path(),
        RELEASE_RAIL_SOURCE_FILE,
        "--profile readiness-profile scripts/check-dogfood-readiness-profile.sh p2p\n",
    );
    temp
}

fn write_file(root: &std::path::Path, relative: &str, text: impl AsRef<str>) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text.as_ref()).unwrap();
}

fn profile_manifest() -> String {
    r#"{
  "profiles": {
    "p2p-networking": {
      "status": "supported",
      "required_by_default": false,
      "description": "bounded target; not public relay/NAT traversal",
      "gate": "scripts/check-dogfood-p2p-networking-harness.sh",
      "capture_gate": "scripts/capture-dogfood-p2p-networking.sh"
    }
  }
}"#
    .to_string()
}

fn checklist_json() -> String {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let families = REQUIRED_EVIDENCE_FAMILY_IDS
        .iter()
        .map(|id| {
            format!(
                r#"{{
      "id": "{id}",
      "status": "ready",
      "description": "required evidence family"
    }}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    format!(
        r#"{{
  "profile": "p2p-networking",
  "status": "supported-bounded",
  "supported_target_boundary": "{TARGET_BOUNDARY}",
  "required_by_default": false,
  "required_evidence_status": "ready",
  "not_satisfied_by": {blockers},
  "required_evidence_families": [
{families}
  ]
}}"#,
        blockers = json_array(REQUIRED_BLOCKERS),
    )
}

fn json_array(values: &[&str]) -> String {
    let body = values
        .iter()
        .map(|value| format!(r#""{value}""#))
        .collect::<Vec<_>>()
        .join(", ");
    format!("[{body}]")
}
