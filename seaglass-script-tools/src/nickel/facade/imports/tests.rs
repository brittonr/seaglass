fn seed_repo(root: &std::path::Path) {
    std::fs::create_dir_all(root.join("docs")).expect("docs");
    for audited_root in super::AUDITED_ROOTS {
        std::fs::create_dir_all(root.join(audited_root)).expect("audited root");
    }
}

#[test]
fn reports_unallowed_facade_import_with_owner_hint() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_repo(temp.path());
    std::fs::write(
        temp.path().join("seaglass-web/src/lib.rs"),
        "use seaglass_nickel::app_config::AppConfig;\n",
    )
    .expect("write source");

    let check_result = super::check(temp.path()).expect("check_result");

    assert_eq!(check_result.findings.len(), 1);
    assert_eq!(check_result.unallowed.len(), 1);
    assert_eq!(
        check_result.unallowed[0].owner,
        "seaglass_config_nickel::app_config"
    );
}

#[test]
fn accepts_allowlisted_facade_import_with_owner_and_gate() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_repo(temp.path());
    let source_line = "use seaglass_nickel::templates::TemplateKind;";
    let source_path = temp
        .path()
        .join("seaglass-web/src/components/template_picker.rs");
    std::fs::create_dir_all(source_path.parent().expect("source parent"))
        .expect("source parent directory");
    std::fs::write(source_path, format!("{source_line}\n")).expect("write source");
    std::fs::write(
        temp.path().join(super::ALLOWLIST_PATH),
        format!(
            "seaglass-web/src/components/template_picker.rs\t{source_line}\tseaglass_config_nickel::templates\tmove template picker behind web template service\n"
        ),
    )
    .expect("write allowlist");

    let check_result = super::check(temp.path()).expect("check_result");

    assert_eq!(check_result.findings.len(), 1);
    assert!(check_result.is_success());
}

#[test]
fn malformed_allowlist_line_fails_closed() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_repo(temp.path());
    std::fs::write(
        temp.path().join(super::ALLOWLIST_PATH),
        "seaglass-web/src/lib.rs\tuse seaglass_nickel::app_config::AppConfig;\n",
    )
    .expect("write allowlist");

    let error = super::check(temp.path()).expect_err("malformed allowlist should fail");

    assert!(matches!(error, super::Error::InvalidAllowlistLine { .. }));
}

#[test]
fn respects_facade_prefix_boundary() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_repo(temp.path());
    std::fs::write(
        temp.path().join("seaglass-web/src/lib.rs"),
        "use seaglass_nickel_codegen::run_from_env;\n",
    )
    .expect("write source");

    let check_result = super::check(temp.path()).expect("check_result");

    assert!(check_result.findings.is_empty());
}

#[test]
fn reports_unmapped_facade_symbol() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_repo(temp.path());
    std::fs::write(
        temp.path().join("seaglass-daemon/src/main.rs"),
        "let _ = seaglass_nickel::legacy_unknown();\n",
    )
    .expect("write source");

    let check_result = super::check(temp.path()).expect("check_result");

    assert_eq!(check_result.findings.len(), 1);
    assert_eq!(check_result.unallowed[0].owner, super::UNKNOWN_OWNER_HINT);
}
