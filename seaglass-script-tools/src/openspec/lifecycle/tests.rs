fn make_base(root: &std::path::Path) {
    std::fs::create_dir_all(root.join("openspec/changes/archive")).expect("changes dir");
}

fn write(path: &std::path::Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent dir");
    }
    std::fs::write(path, content).expect("write file");
}

fn fixture_options(root: &std::path::Path) -> super::Options {
    super::Options {
        repo_root: root.to_path_buf(),
        skip_openspec_validate: true,
    }
}

#[test]
fn accepts_cairn_tree_without_legacy_tree() {
    let temp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(temp.path().join(".cairn/changes")).expect("cairn changes dir");

    let outcome = super::check(&fixture_options(temp.path())).expect("check succeeds");

    assert!(outcome.active_changes.is_empty());
}

#[test]
fn sorts_cairn_active_changes() {
    let temp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(temp.path().join(".cairn/changes/z-change")).expect("z");
    std::fs::create_dir_all(temp.path().join(".cairn/changes/a-change")).expect("a");
    write(&temp.path().join(".cairn/changes/note.txt"), "not a dir");

    let outcome = super::check(&fixture_options(temp.path())).expect("check succeeds");

    assert_eq!(outcome.active_changes, vec!["a-change", "z-change"]);
}

#[test]
fn accepts_active_drain_state() {
    let temp = tempfile::tempdir().expect("tempdir");
    make_base(temp.path());
    std::fs::create_dir_all(temp.path().join("openspec/changes/current-change"))
        .expect("active change");
    write(
        &temp.path().join("openspec/changes/.drain-state.md"),
        "# Drain State\n- Current change: current-change\n- Current task: fixture\n- Status: verifying\n",
    );

    let outcome = super::check(&fixture_options(temp.path())).expect("check succeeds");

    assert_eq!(outcome.active_changes, vec!["current-change"]);
}

#[test]
fn rejects_archived_drain_state() {
    let temp = tempfile::tempdir().expect("tempdir");
    make_base(temp.path());
    std::fs::create_dir_all(
        temp.path()
            .join("openspec/changes/archive/2026-05-05-old-change"),
    )
    .expect("archive change");
    write(
        &temp.path().join("openspec/changes/.drain-state.md"),
        "# Drain State\n- Current change: 2026-05-05-old-change\n- Current task: fixture\n- Status: verifying\n",
    );

    let failure = super::check(&fixture_options(temp.path())).expect_err("check fails");

    assert!(failure
        .to_string()
        .contains("stale drain state points at archived change"));
}

#[test]
fn rejects_missing_drain_state_change() {
    let temp = tempfile::tempdir().expect("tempdir");
    make_base(temp.path());
    write(
        &temp.path().join("openspec/changes/.drain-state.md"),
        "# Drain State\n- Current change: missing-change\n- Current task: fixture\n- Status: verifying\n",
    );

    let failure = super::check(&fixture_options(temp.path())).expect_err("check fails");

    assert!(failure
        .to_string()
        .contains("drain state points at missing active change"));
}

#[test]
fn accepts_archive_prefix_for_active_change() {
    let temp = tempfile::tempdir().expect("tempdir");
    make_base(temp.path());
    std::fs::create_dir_all(temp.path().join("openspec/changes/current-change"))
        .expect("active change");
    write(
        &temp.path().join("openspec/changes/.drain-state.md"),
        "# Drain State\n- Current change: archive/current-change\n",
    );

    let outcome = super::check(&fixture_options(temp.path())).expect("check succeeds");

    assert_eq!(outcome.active_changes, vec!["current-change"]);
}

#[test]
fn sorts_active_changes_and_ignores_reserved_dirs_and_files() {
    let temp = tempfile::tempdir().expect("tempdir");
    make_base(temp.path());
    std::fs::create_dir_all(temp.path().join("openspec/changes/z-change")).expect("z");
    std::fs::create_dir_all(temp.path().join("openspec/changes/a-change")).expect("a");
    std::fs::create_dir_all(temp.path().join("openspec/changes/_done")).expect("done");
    write(&temp.path().join("openspec/changes/note.txt"), "not a dir");

    let outcome = super::check(&fixture_options(temp.path())).expect("check succeeds");

    assert_eq!(outcome.active_changes, vec!["a-change", "z-change"]);
}
