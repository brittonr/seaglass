use super::*;

pub(super) fn run_all(
    repo_root: &std::path::Path,
    options: &Options,
    state: &mut state::Rail,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!state.readiness_profile.is_empty());

    let cargo_target_dir = target_dir(repo_root);
    run_repository(repo_root, options, state)?;
    run_surface(repo_root, options, state)?;
    run_headless(repo_root, state, &cargo_target_dir)?;
    run_octet_deny_all_gate(repo_root, state)
}

pub(super) fn target_dir(repo_root: &std::path::Path) -> String {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!SUMMARY_SCOPE.is_empty());

    std::env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| {
        repo_root
            .join("target/dogfood-release-readiness-cargo")
            .display()
            .to_string()
    })
}

fn run_repository(
    repo_root: &std::path::Path,
    options: &Options,
    state: &mut state::Rail,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!state.readiness_profile.is_empty());

    runner::run(
        repo_root,
        state,
        "Repository hygiene",
        runner::GateKind::Clean {
            allow_dirty: options.allow_dirty,
        },
    )?;
    run_command(
        repo_root,
        state,
        "Cairn lifecycle",
        commands::openspec_lifecycle_gate(),
    )?;
    run_command(
        repo_root,
        state,
        "Cairn validation",
        commands::cairn_validation_gate(),
    )?;
    run_command(repo_root, state, "Whitespace", commands::whitespace_gate())?;
    run_command(
        repo_root,
        state,
        "Generated artifact drift",
        commands::generated_artifact_gate(),
    )?;
    run_command(
        repo_root,
        state,
        "Output path authority",
        commands::output_path_gate(),
    )?;
    run_command(
        repo_root,
        state,
        "WASM shell harness",
        commands::wasm_shell_gate(),
    )?;
    run_command(
        repo_root,
        state,
        "Browser UI dogfood workflow",
        commands::browser_ui_gate(),
    )
}

fn run_surface(
    repo_root: &std::path::Path,
    options: &Options,
    state: &mut state::Rail,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!options.readiness_profile.is_empty());

    run_command(
        repo_root,
        state,
        "Dogfood supported-surface matrix",
        commands::surface_gate(),
    )?;
    run_command(
        repo_root,
        state,
        "Full test harness matrix",
        commands::full_harness_gate(),
    )?;
    run_command(
        repo_root,
        state,
        "Example fixture inventory coverage",
        commands::example_fixture_coverage_gate(),
    )?;
    run_command(
        repo_root,
        state,
        "Example fixture execution coverage",
        commands::example_fixture_execution_gate(),
    )?;
    run_command(
        repo_root,
        state,
        "Dogfood evidence index",
        commands::evidence_index_gate(),
    )?;
    run_command(
        repo_root,
        state,
        "Readiness promotion profile",
        commands::profile_gate(&options.readiness_profile),
    )
}

fn run_headless(
    repo_root: &std::path::Path,
    state: &mut state::Rail,
    cargo_target_dir: &str,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!cargo_target_dir.is_empty());

    runner::run(
        repo_root,
        state,
        "Headless CLI fixture",
        runner::GateKind::HeadlessFixture {
            cargo_target_dir: cargo_target_dir.to_string(),
        },
    )?;
    run_command(
        repo_root,
        state,
        "Full headless receipt matrix",
        commands::receipt_matrix_gate(cargo_target_dir),
    )?;
    run_command(
        repo_root,
        state,
        "Headless release build",
        commands::headless_gate(cargo_target_dir),
    )
}

pub(super) fn run_octet_deny_all_gate(
    repo_root: &std::path::Path,
    state: &mut state::Rail,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!SUMMARY_SCOPE.is_empty());

    run_command(
        repo_root,
        state,
        "Octet workspace deny-all",
        commands::octet_deny_all_gate(),
    )
}

fn run_command(
    repo_root: &std::path::Path,
    state: &mut state::Rail,
    name: &'static str,
    command: state::GateCommand,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!name.is_empty());

    runner::run(repo_root, state, name, runner::GateKind::Command(command))
}
