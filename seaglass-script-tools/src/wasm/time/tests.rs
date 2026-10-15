const EXPECTED_UNGATED_FINDINGS: usize = 2;
const FIRST_LINE_NUMBER: usize = 1;
const SECOND_LINE_NUMBER: usize = 2;
const SINGLE_CHECKED_FILE: u64 = 1;
const SINGLE_FAILED_CRATE: u64 = 1;
const SINGLE_FINDING: usize = 1;

#[test]
fn reports_ungated_std_import_and_now_call() {
    let temp = tempfile::tempdir().expect("tempdir");
    let src = temp.path().join("seaglass-web/src");
    std::fs::create_dir_all(&src).expect("src");
    std::fs::write(
        src.join("lib.rs"),
        "use std::time::Instant;\nfn f() { let _ = std::time::SystemTime::now(); }\n",
    )
    .expect("write");

    let outcome = super::check(temp.path()).expect("report");

    assert!(!outcome.is_success());
    assert_eq!(outcome.failure_count(), SINGLE_FAILED_CRATE);
    assert_eq!(outcome.crates[0].findings.len(), EXPECTED_UNGATED_FINDINGS);
    assert_eq!(outcome.crates[0].findings[0].line_number, FIRST_LINE_NUMBER);
    assert_eq!(
        outcome.crates[0].findings[1].line_number,
        SECOND_LINE_NUMBER
    );
}

#[test]
fn allows_duration_type_references_comments_and_cfg_gated_native_calls() {
    let temp = tempfile::tempdir().expect("tempdir");
    let src = temp.path().join("seaglass-viewmodel/src");
    std::fs::create_dir_all(&src).expect("src");
    std::fs::write(
        src.join("lib.rs"),
        "// use std::time::Instant;\nuse std::time::Duration;\nstruct S { when: Option<std::time::SystemTime> }\n#[cfg(not(target_arch = \"wasm32\"))]\nuse std::time::Instant;\n#[cfg(not(target_arch = \"wasm32\"))]\nfn f() { let _ = std::time::SystemTime::now(); }\n",
    )
    .expect("write");

    let outcome = super::check(temp.path()).expect("report");

    assert!(outcome.is_success());
    assert_eq!(outcome.crates[0].checked_files, SINGLE_CHECKED_FILE);
}

#[test]
fn detects_grouped_std_imports() {
    let temp = tempfile::tempdir().expect("tempdir");
    let src = temp.path().join("tiered-cache/src");
    std::fs::create_dir_all(&src).expect("src");
    std::fs::write(src.join("lib.rs"), "use std::time::{Duration, Instant};\n").expect("write");

    let outcome = super::check(temp.path()).expect("report");

    assert!(!outcome.is_success());
    assert_eq!(outcome.crates[0].findings.len(), SINGLE_FINDING);
}

#[test]
fn skips_missing_legacy_source_dirs() {
    let temp = tempfile::tempdir().expect("tempdir");

    let outcome = super::check(temp.path()).expect("report");

    assert!(outcome.crates.is_empty());
}
