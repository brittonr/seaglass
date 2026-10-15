fn write(path: &std::path::Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent directory");
    }
    std::fs::write(path, content).expect("write fixture");
}

fn complete_repo() -> tempfile::TempDir {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let temp = tempfile::tempdir().expect("tempdir");
    write(
        &temp.path().join(".cairn/changes/demo/tasks.md"),
        "- [x] [serial] Implement rail. r[openspec-authoring.metrics-omission-prevention-rail]\n\
           - Trace: r[openspec-authoring.metrics-omission-prevention-rail]\n\
           - Verification: inspect docs/review-metrics-omission-prevention.md\n\
         - [ ] [depends:index-update] Run final focused verification, Cairn validation/gates, diff hygiene, then sync/archive when complete. r[openspec-authoring.metrics-omission-prevention-rail]\n\
           - Trace: r[openspec-authoring.metrics-omission-prevention-rail]\n\
           - Verification: final receipt under `evidence/final/`; `nix run .#cairn -- validate --root .`; `git diff --check`\n",
    );
    write(
        &temp.path().join(".cairn/changes/demo/design.md"),
        "## Verification Plan\n\
         - `nix run .#cairn -- validate --root .`\n\
         - `git diff --check`\n",
    );
    temp
}

#[test]
fn accepts_complete_repo_local_rail() {
    let temp = complete_repo();
    let check_result = super::check(temp.path()).expect("complete rail");
    assert_eq!(check_result.active_changes_checked, 1);
    assert_eq!(check_result.task_files_checked, 1);
    assert_eq!(check_result.design_files_checked, 1);
}

#[test]
fn rejects_task_without_trace() {
    let temp = complete_repo();
    write(
        &temp.path().join(".cairn/changes/demo/tasks.md"),
        "- [ ] [serial] Missing trace. r[openspec-authoring.metrics-omission-prevention-rail]\n\
           - Verification: inspect evidence/final/demo.txt\n",
    );
    let error = super::check(temp.path()).expect_err("missing trace");
    assert!(matches!(error, super::Error::TaskMissingTrace { .. }));
}

#[test]
fn rejects_closeout_without_final_receipt() {
    let temp = complete_repo();
    write(
        &temp.path().join(".cairn/changes/demo/tasks.md"),
        "- [ ] [depends:index-update] Run final focused verification, Cairn validation/gates, diff hygiene, then sync/archive when complete. r[openspec-authoring.metrics-omission-prevention-rail]\n\
           - Trace: r[openspec-authoring.metrics-omission-prevention-rail]\n\
           - Verification: `nix run .#cairn -- validate --root .`; `git diff --check`\n",
    );
    let error = super::check(temp.path()).expect_err("missing receipt");
    assert!(matches!(
        error,
        super::Error::CloseoutMissingFinalReceipt { .. }
    ));
}

