use super::*;
use std::os::unix::fs::PermissionsExt;

#[test]
fn parses_support_matrix_rows() {
    let rows = parse::rows(&support_doc_fixture(
        "supported",
        "`scripts/gate.sh`",
        "handoff",
    ))
    .expect("rows");

    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0].surface, "Headless `seaglass-run` batch workflow");
    assert_eq!(rows[0].label, "supported");
}

#[test]
fn rejects_unknown_labels() {
    let temp = fixture_repo("mystery", "`scripts/gate.sh`", "handoff");
    let rows = parse::rows(&std::fs::read_to_string(temp.path().join(SUPPORT_DOC)).unwrap())
        .expect("rows");

    let error = rules::rows(temp.path(), &rows).expect_err("unknown label");

    assert!(error.to_string().contains("unknown support label"));
}

#[test]
fn rejects_rows_without_evidence() {
    let temp = fixture_repo("supported", "TBD", "handoff");
    let rows = parse::rows(&std::fs::read_to_string(temp.path().join(SUPPORT_DOC)).unwrap())
        .expect("rows");

    let error = rules::rows(temp.path(), &rows).expect_err("missing evidence");

    assert!(error
        .to_string()
        .contains("supported surface lacks evidence"));
}

#[test]
fn rejects_missing_script_evidence_path() {
    let temp = fixture_repo("supported", "`scripts/missing.sh`", "handoff");
    let rows = parse::rows(&std::fs::read_to_string(temp.path().join(SUPPORT_DOC)).unwrap())
        .expect("rows");

    let error = rules::rows(temp.path(), &rows).expect_err("missing script");

    assert!(error
        .to_string()
        .contains("supported surface evidence path does not exist"));
}

#[test]
fn accepts_archived_evidence_from_cairn_archive() {
    let temp = fixture_repo(
        "supported",
        "`scripts/gate.sh`; archived `prove-headless-runner-dogfood-receipts` evidence",
        "handoff",
    );
    std::fs::create_dir_all(
        temp.path()
            .join(".cairn/archive/2026-05-06-headless-evidence"),
    )
    .expect("archive dir");
    let rows = parse::rows(&std::fs::read_to_string(temp.path().join(SUPPORT_DOC)).unwrap())
        .expect("rows");

    rules::rows(temp.path(), &rows).expect("cairn archive evidence");
}

#[test]
fn rejects_archived_evidence_when_archive_is_missing() {
    let temp = fixture_repo(
        "supported",
        "`scripts/gate.sh`; archived `prove-headless-runner-dogfood-receipts` evidence",
        "handoff",
    );
    let rows = parse::rows(&std::fs::read_to_string(temp.path().join(SUPPORT_DOC)).unwrap())
        .expect("rows");

    let error = rules::rows(temp.path(), &rows).expect_err("missing archive");

    assert!(error
        .to_string()
        .contains("supported surface cites archived evidence"));
}

#[test]
fn rejects_missing_cited_cairn_archive_path() {
    let temp = fixture_repo(
        "supported",
        "`scripts/gate.sh`; archived Cairn change `.cairn/archive/2026-05-06-missing/`",
        "handoff",
    );
    let rows = parse::rows(&std::fs::read_to_string(temp.path().join(SUPPORT_DOC)).unwrap())
        .expect("rows");

    let error = rules::rows(temp.path(), &rows).expect_err("missing cairn archive path");

    assert!(error
        .to_string()
        .contains("supported surface evidence path does not exist"));
}

#[test]
fn validates_cross_document_contracts() {
    let temp = fixture_repo("supported", "`scripts/gate.sh`", "handoff");
    let surface_document = std::fs::read_to_string(temp.path().join(SUPPORT_DOC)).unwrap();

    docs::cross(temp.path(), &surface_document).expect("cross docs");
}

#[test]
fn extracts_only_repo_relative_backtick_paths() {
    let paths = parse::backtick_paths(
        "`scripts/a.sh`; `cargo test -p crate`; `docs/a.md`, `.cairn/archive/x/`, `target/nope`",
    );

    assert_eq!(
        paths,
        vec!["scripts/a.sh", "docs/a.md", ".cairn/archive/x/"]
    );
}

fn fixture_repo(
    label: &str,
    evidence: impl AsRef<str>,
    handoff: impl AsRef<str>,
) -> tempfile::TempDir {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let evidence = evidence.as_ref();
    let handoff = handoff.as_ref();
    let temp = tempfile::tempdir().expect("tempdir");
    write_file(
        temp.path(),
        SUPPORT_DOC,
        support_doc_fixture(label, evidence, handoff),
    );
    write_file(
        temp.path(),
        README,
        "See docs/dogfood-supported-surface.md for dogfood support.\n",
    );
    write_file(
        temp.path(),
        RELEASE_READINESS_DOC,
        "See dogfood-supported-surface.md and scripts/check-dogfood-readiness-profile.sh.\n",
    );
    write_file(temp.path(), READINESS_PROFILE_MANIFEST, "{}\n");
    write_file(
        temp.path(),
        RELEASE_RAIL,
        "#!/usr/bin/env bash\nexec cargo run -p seaglass-script-tools --bin dogfood-release-readiness -- \"$@\"\n",
    );
    write_file(temp.path(), RELEASE_RAIL_SOURCE, "release rail root\n");
    write_file(
        temp.path(),
        RELEASE_RAIL_RENDER_SOURCE,
        "unsupported-surfaces: none for required dogfood promotion gates\n",
    );
    write_file(
        temp.path(),
        RELEASE_RAIL_GATES_SOURCE,
        "Readiness promotion profile\n",
    );
    write_executable(
        temp.path(),
        "scripts/gate.sh",
        "#!/usr/bin/env bash\nexit 0\n",
    );
    temp
}

fn support_doc_fixture(label: &str, evidence: impl AsRef<str>, handoff: impl AsRef<str>) -> String {
    let evidence = evidence.as_ref();
    let handoff = handoff.as_ref();
    format!(
        "# Dogfood supported surface\n\n{}\n| Surface | Label | Evidence | Failure / rollback handoff |\n| --- | --- | --- | --- |\n| Headless `seaglass-run` batch workflow | {label} | {evidence} | {handoff} |\n| Audit receipts and report JSON | preview | docs | handoff |\n| Booted VM/app matrix | preview | docs | handoff |\n| Browser dogfood UI smoke | preview | docs | handoff |\n| Public production deployment/SLA/customer release | unsupported | docs | handoff |\n{}\n\nSee dogfood-readiness-profiles.json and check-dogfood-readiness-profile.sh.\n",
        MATRIX_START, MATRIX_END
    )
}

fn write_file(root: &std::path::Path, relative: &str, content: impl AsRef<str>) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
    std::fs::write(path, content.as_ref()).expect("write file");
}

fn write_executable(root: &std::path::Path, relative: &str, content: impl AsRef<str>) {
    let path = root.join(relative);
    write_file(root, relative, content.as_ref());
    let mut permissions = std::fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions).expect("chmod");
}
