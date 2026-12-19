use super::*;

fn repo() -> tempfile::TempDir {
    let temp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(temp.path().join("scripts")).expect("scripts");
    std::fs::create_dir(temp.path().join("openspec")).expect("openspec");
    std::fs::write(temp.path().join("Cargo.toml"), "[workspace]\n").expect("cargo");
    std::process::Command::new("git")
        .arg("init")
        .arg("--quiet")
        .current_dir(temp.path())
        .status()
        .expect("git init");
    temp
}

fn track(temp: &tempfile::TempDir, path: &str, content: impl AsRef<str>) {
    let full_path = temp.path().join(path);
    if let Some(parent) = full_path.parent() {
        std::fs::create_dir_all(parent).expect("parent dir");
    }
    std::fs::write(&full_path, content.as_ref()).expect("script");
    let status = std::process::Command::new("git")
        .arg("add")
        .arg(path)
        .current_dir(temp.path())
        .status()
        .expect("git add");
    assert!(status.success());
}

#[test]
fn rejects_pending_for_live_scripts() {
    let temp = repo();
    track(&temp, "scripts/check.sh", "#!/usr/bin/env sh\n");
    let inventory = Catalog {
        schema_version: 1,
        scripts: vec![ScriptEntry {
            path: "scripts/check.sh".to_string(),
            status: ScriptStatus::Pending,
            rust_implementation: None,
            category: Some("test".to_string()),
        }],
    };

    let error = validate(temp.path(), &inventory).expect_err("invalid inventory");

    assert!(error
        .to_string()
        .contains("pending non-Rust script is not allowed"));
}

#[test]
fn accepts_rust_backed_compatibility_launcher() {
    let temp = repo();
    std::fs::create_dir_all(temp.path().join("seaglass-script-tools/src/bin")).expect("bin dir");
    std::fs::write(
        temp.path().join("seaglass-script-tools/src/bin/check.rs"),
        "fn main() {}\n",
    )
    .expect("rust implementation");
    track(
        &temp,
        "scripts/check.sh",
        "#!/usr/bin/env bash\nexec cargo run --quiet -p seaglass-script-tools --bin check -- \"$@\"\n",
    );
    let inventory = Catalog {
        schema_version: 1,
        scripts: vec![ScriptEntry {
            path: "scripts/check.sh".to_string(),
            status: ScriptStatus::CompatibilityLauncher,
            rust_implementation: Some("seaglass-script-tools/src/bin/check.rs".to_string()),
            category: Some("test".to_string()),
        }],
    };

    let check_result = validate(temp.path(), &inventory).expect("valid inventory");

    assert_eq!(check_result.total_entries, 1);
    assert_eq!(check_result.compatibility_launchers, 1);
    assert_eq!(check_result.live_shell_or_python, 1);
}

fn test_target_launcher(temp: &tempfile::TempDir, launcher: &str) -> Catalog {
    std::fs::create_dir_all(temp.path().join("harness/tests")).expect("tests dir");
    std::fs::write(
        temp.path().join("harness/Cargo.toml"),
        "[package]\nname = \"harness\"\n\n[[test]]\nname = \"s3_live\"\npath = \"tests/s3live.rs\"\n\n[dependencies]\n",
    )
    .expect("manifest");
    std::fs::write(temp.path().join("harness/tests/s3live.rs"), "\n").expect("test");
    track(temp, "scripts/check-s3.sh", launcher);
    Catalog {
        schema_version: 1,
        scripts: vec![ScriptEntry {
            path: "scripts/check-s3.sh".to_string(),
            status: ScriptStatus::CompatibilityLauncher,
            rust_implementation: Some("harness/tests/s3live.rs".to_string()),
            category: Some("test".to_string()),
        }],
    }
}

#[test]
fn accepts_launcher_running_declared_cargo_test_target() {
    let temp = repo();
    let inventory = test_target_launcher(
        &temp,
        "#!/usr/bin/env bash\ncargo nextest run -p harness --test s3_live \"$@\"\n",
    );

    let check_result = validate(temp.path(), &inventory).expect("valid inventory");

    assert_eq!(check_result.compatibility_launchers, 1);
}

#[test]
fn rejects_launcher_running_another_cargo_test_target() {
    let temp = repo();
    let inventory = test_target_launcher(
        &temp,
        "#!/usr/bin/env bash\ncargo nextest run -p harness --test postgres_live\n",
    );

    let error = validate(temp.path(), &inventory).expect_err("invalid inventory");

    assert!(error
        .to_string()
        .contains("must exec Rust implementation --test s3_live"));
}

#[test]
fn ignores_archived_cairn_change_notes() {
    let temp = repo();
    track(
        &temp,
        ".cairn/archive/2026-01-01-change/notes/check.py",
        "print('note')\n",
    );
    let inventory = Catalog {
        schema_version: 1,
        scripts: Vec::new(),
    };

    let check_result = validate(temp.path(), &inventory).expect("valid inventory");

    assert_eq!(check_result.live_shell_or_python, 0);
}

#[test]
fn rejects_non_runtime_exception_without_live_script() {
    let temp = repo();
    let inventory = Catalog {
        schema_version: 1,
        scripts: vec![ScriptEntry {
            path: "notes/gone.py".to_string(),
            status: ScriptStatus::NonRuntimeException,
            rust_implementation: None,
            category: Some("archived-note".to_string()),
        }],
    };

    let error = validate(temp.path(), &inventory).expect_err("invalid inventory");

    assert!(error
        .to_string()
        .contains("non-runtime exception is not a live tracked script: notes/gone.py"));
}

#[test]
fn rejects_unclassified_live_scripts() {
    let temp = repo();
    track(&temp, "scripts/check.py", "print('ok')\n");
    let inventory = Catalog {
        schema_version: 1,
        scripts: Vec::new(),
    };

    let error = validate(temp.path(), &inventory).expect_err("invalid inventory");

    assert!(error
        .to_string()
        .contains("unclassified live shell/python script"));
}

#[test]
fn rejects_unclassified_tracked_script_outside_scripts_dir() {
    let temp = repo();
    track(&temp, "examples/demo.sh", "#!/usr/bin/env sh\n");
    let inventory = Catalog {
        schema_version: 1,
        scripts: Vec::new(),
    };

    let error = validate(temp.path(), &inventory).expect_err("invalid inventory");

    assert!(error
        .to_string()
        .contains("unclassified live shell/python script: examples/demo.sh"));
}

#[test]
fn accepts_explicit_non_runtime_exception_outside_scripts_dir() {
    let temp = repo();
    track(
        &temp,
        "plugin-templates/python/plugin.py",
        "print('template')\n",
    );
    let inventory = Catalog {
        schema_version: 1,
        scripts: vec![ScriptEntry {
            path: "plugin-templates/python/plugin.py".to_string(),
            status: ScriptStatus::NonRuntimeException,
            rust_implementation: None,
            category: Some("language-template".to_string()),
        }],
    };

    let check_result = validate(temp.path(), &inventory).expect("valid inventory");

    assert_eq!(check_result.non_runtime_exceptions, 1);
    assert_eq!(check_result.live_shell_or_python, 1);
}

#[test]
fn rejects_migrated_shell_script_that_still_exists() {
    let temp = repo();
    track(&temp, "scripts/check.sh", "#!/usr/bin/env sh\n");
    let inventory = Catalog {
        schema_version: 1,
        scripts: vec![ScriptEntry {
            path: "scripts/check.sh".to_string(),
            status: ScriptStatus::Migrated,
            rust_implementation: Some("seaglass-script-tools/src/bin/check.rs".to_string()),
            category: None,
        }],
    };

    let error = validate(temp.path(), &inventory).expect_err("invalid inventory");

    assert!(error
        .to_string()
        .contains("migrated script still exists as shell/python behavior owner"));
}

fn operator_tool_inventory() -> Catalog {
    Catalog {
        schema_version: 1,
        scripts: vec![ScriptEntry {
            path: "scripts/release-check.sh".to_string(),
            status: ScriptStatus::NonRuntimeException,
            rust_implementation: None,
            category: Some(OPERATOR_TOOL.to_string()),
        }],
    }
}

#[test]
fn accepts_operator_tool_that_no_rail_invokes() {
    let temp = repo();
    track(
        &temp,
        "scripts/release-check.sh",
        "#!/usr/bin/env sh\ngit status\n",
    );
    track(
        &temp,
        "docs/release.md",
        "Run scripts/release-check.sh by hand.\n",
    );

    let check_result = validate(temp.path(), &operator_tool_inventory()).expect("valid inventory");

    assert_eq!(check_result.non_runtime_exceptions, 1);
}

#[test]
fn rejects_operator_tool_named_by_a_hook() {
    let temp = repo();
    track(
        &temp,
        "scripts/release-check.sh",
        "#!/usr/bin/env sh\ngit status\n",
    );
    track(
        &temp,
        ".pre-commit-config.yaml",
        "repos:\n  - repo: local\n    hooks:\n      - id: release\n        entry: scripts/release-check.sh\n",
    );

    let error = validate(temp.path(), &operator_tool_inventory()).expect_err("invalid inventory");

    assert!(error.to_string().contains(
        "operator-tool scripts/release-check.sh is invoked by rail source .pre-commit-config.yaml"
    ));
}

#[test]
fn rejects_non_runtime_category_outside_the_vocabulary() {
    let temp = repo();
    track(&temp, "scripts/tool.sh", "#!/usr/bin/env sh\n");
    let inventory = Catalog {
        schema_version: 1,
        scripts: vec![ScriptEntry {
            path: "scripts/tool.sh".to_string(),
            status: ScriptStatus::NonRuntimeException,
            rust_implementation: None,
            category: Some("misc".to_string()),
        }],
    };

    let error = validate(temp.path(), &inventory).expect_err("invalid inventory");

    assert!(error
        .to_string()
        .contains("non-runtime exception scripts/tool.sh has category misc"));
}
