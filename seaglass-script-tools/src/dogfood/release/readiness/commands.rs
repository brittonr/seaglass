use super::*;

pub(super) fn openspec_lifecycle_gate() -> state::GateCommand {
    state::GateCommand::new("scripts/check-openspec-lifecycle.sh", &[])
}

pub(super) fn cairn_validation_gate() -> state::GateCommand {
    state::GateCommand::new("nix", &["run", ".#cairn", "--", "validate", "--root", "."])
}

pub(super) fn whitespace_gate() -> state::GateCommand {
    state::GateCommand::new("git", &["diff", "--check"])
}

pub(super) fn generated_artifact_gate() -> state::GateCommand {
    state::GateCommand::new("scripts/check-generated-artifacts.sh", &[])
}

pub(super) fn output_path_gate() -> state::GateCommand {
    state::GateCommand::new("scripts/check-output-path-authority.sh", &[])
}

pub(super) fn wasm_shell_gate() -> state::GateCommand {
    state::GateCommand::new("scripts/check-wasm-shell-harness.sh", &[])
}

pub(super) fn browser_ui_gate() -> state::GateCommand {
    state::GateCommand::new("scripts/check-dogfood-ui-parity-smoke.sh", &[])
}

pub(super) fn surface_gate() -> state::GateCommand {
    state::GateCommand::new("scripts/check-dogfood-supported-surface.sh", &[])
}

pub(super) fn full_harness_gate() -> state::GateCommand {
    state::GateCommand::new("scripts/check-full-test-harness-matrix.sh", &[])
}

pub(super) fn example_fixture_coverage_gate() -> state::GateCommand {
    state::GateCommand::new("scripts/check-example-fixture-coverage.sh", &[])
}

pub(super) fn example_fixture_execution_gate() -> state::GateCommand {
    state::GateCommand::new("scripts/check-example-fixture-execution.sh", &[])
}

pub(super) fn evidence_index_gate() -> state::GateCommand {
    state::GateCommand::new("scripts/check-dogfood-readiness-evidence-index.rs", &[])
        .env("RUSTC_WRAPPER", "")
        .env("CARGO_INCREMENTAL", "0")
}

pub(super) fn profile_gate(profile: &str) -> state::GateCommand {
    debug_assert!(!profile.is_empty());
    debug_assert!(!SUMMARY_SCOPE.is_empty());

    state::GateCommand::new(
        "scripts/check-dogfood-readiness-profile.sh",
        &["--profile", profile],
    )
}

pub(super) fn receipt_matrix_gate(cargo_target_dir: &str) -> state::GateCommand {
    debug_assert!(!cargo_target_dir.is_empty());
    debug_assert!(!SUMMARY_SCOPE.is_empty());

    state::GateCommand::new(
        "cargo",
        &[
            "test",
            "-p",
            "seaglass-cli",
            "--test",
            "audit_receipt_acceptance",
        ],
    )
    .env("CARGO_TARGET_DIR", cargo_target_dir)
    .env("RUSTC_WRAPPER", "")
    .env("CARGO_INCREMENTAL", "0")
}

pub(super) fn headless_gate(cargo_target_dir: &str) -> state::GateCommand {
    debug_assert!(!cargo_target_dir.is_empty());
    debug_assert!(!SUMMARY_SCOPE.is_empty());

    state::GateCommand::new(
        "cargo",
        &[
            "build",
            "--release",
            "-p",
            "seaglass-cli",
            "--bin",
            "seaglass-run",
        ],
    )
    .env("CARGO_TARGET_DIR", cargo_target_dir)
    .env("RUSTC_WRAPPER", "")
}

pub(super) fn octet_deny_all_gate() -> state::GateCommand {
    state::GateCommand::new("scripts/octet-check.sh", &[])
        .env("RUSTC_WRAPPER", "")
        .env("CARGO_INCREMENTAL", "0")
}
