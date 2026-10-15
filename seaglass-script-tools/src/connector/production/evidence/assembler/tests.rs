use super::*;

#[test]
fn accepts_adapter_fixtures() {
    let root = crate::connector_script_checks::repo_root();

    self_test(&root).expect("assembler fixtures should pass");
}

#[test]
fn rejects_missing_family_fixture() {
    let root = crate::connector_script_checks::repo_root();
    let fixture: serde_json::Value = serde_json::from_str(
        &read(
            root.join("docs/fixtures/connector-production-evidence-assembler")
                .join("negative-missing-family.json"),
        )
        .expect("fixture readable"),
    )
    .expect("fixture parses");

    let error = assemble(&fixture).expect_err("missing family");

    assert!(error.contains("missing evidence family"));
}
