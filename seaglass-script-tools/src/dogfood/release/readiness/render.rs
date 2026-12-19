use super::*;

pub(super) fn print_status(state: &state::Rail, markdown_path: &std::path::Path) {
    debug_assert!(!markdown_path.as_os_str().is_empty());
    debug_assert!(!state.readiness_profile.is_empty());

    if state.blocked != 0 {
        eprintln!(
            "dogfood release-readiness rail blocked: {} gate(s); report: {}",
            state.blocked,
            markdown_path.display()
        );
    } else if state.failures != 0 {
        eprintln!(
            "dogfood release-readiness rail failed: {} gate(s); report: {}",
            state.failures,
            markdown_path.display()
        );
    } else {
        println!(
            "dogfood release-readiness rail passed: {}",
            markdown_path.display()
        );
    }
}
pub(super) fn initial_report(
    repo_root: &std::path::Path,
    options: &Options,
    state: &state::Rail,
) -> Result<String> {
    let revision = io::command_text(repo_root, "git", &["rev-parse", "HEAD"])?;
    let generated_at = io::command_text(repo_root, "date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"])?;
    Ok(format!(
        "# Dogfood release-readiness rail\n\n- revision: `{revision}`\n- generated-at: `{generated_at}`\n- allow-dirty: `{}`\n- readiness-profile: `{}`\n- scope: internal dogfood readiness, not public production release\n\n## Gate inventory\n\n| Gate | Classification | std::process::Command |\n| --- | --- | --- |\n| Repository hygiene | required | clean worktree unless `--allow-dirty` is set |\n| Cairn lifecycle + validation | required | `scripts/check-openspec-lifecycle.sh`, `nix run .#cairn -- validate --root .` |\n| Whitespace | required | `git diff --check` |\n| Generated artifacts | required | `scripts/check-generated-artifacts.sh` |\n| Output path authority | required | `scripts/check-output-path-authority.sh` |\n| WASM shell behavior | required | `scripts/check-wasm-shell-harness.sh` |\n| Headless CLI fixture | required | audit-receipts fixture via `seaglass-run` |\n| Full headless receipt matrix | required | `cargo test -p seaglass-cli --test audit_receipt_acceptance` |\n| Headless release build | required | `cargo build --release -p seaglass-cli --bin seaglass-run` |\n| Browser UI dogfood workflow | required | `scripts/check-dogfood-ui-parity-smoke.sh` |\n| Supported-surface matrix | required | `scripts/check-dogfood-supported-surface.sh` |\n| Full test harness matrix | required | `scripts/check-full-test-harness-matrix.sh` |\n| Example fixture inventory coverage | required | `scripts/check-example-fixture-coverage.sh` |\n| Example fixture execution coverage | required | `scripts/check-example-fixture-execution.sh` |\n| Readiness promotion profile | required | `scripts/check-dogfood-readiness-profile.sh --profile {}` |\n| Octet workspace deny-all | required | `scripts/octet-check.sh` |\n| Booted VM/app matrix | optional-expensive | not run by default; use dedicated VM app and OMP browser rails when promotion requires them |\n\n## Optional expensive checks not evaluated by default\n\n- Booted VM/app HTTP smoke is not launched by this rail.\n- Broad browser/device matrices are not launched by this rail.\n- Promotion profiles are defined in `docs/dogfood-readiness-profiles.json`; non-default profiles fail closed until executable evidence exists.\n- This report is dogfood-readiness evidence for the listed local gates only.\n\n## Results\n\n",
        options.allow_dirty, state.readiness_profile, state.readiness_profile
    ))
}

pub(super) fn final_summary(state: &state::Rail) -> String {
    format!(
        "## Summary\n\n- status: `{}`\n- total-failures: `{}`\n- blocked-gates: `{}`\n- unsupported-surfaces: none for required dogfood promotion gates\n",
        state.status().as_str(),
        state.failures,
        state.blocked
    )
}

pub(super) fn emit_operator_summary(
    state: &state::Rail,
    summary_json: Option<&std::path::Path>,
) -> Result<String> {
    debug_assert!(!state.report.as_os_str().is_empty());
    debug_assert!(!state.log_dir.as_os_str().is_empty());

    let failed_names = join_or_none(&state.failed_gates);
    let blocked_names = join_or_none(&state.blocked_gates);
    let optional_names = join_or_none(&state.optional_expensive_exclusions);
    let output = format!(
        "\nOperator readiness summary\n- status: {}\n- required-gates-failed: {}\n- failed-gates: {}\n- blocked-gates: {}\n- optional-expensive-not-run: {}\n- readiness-profile: {}\n- report: {}\n- logs: {}\n- scope: {SUMMARY_SCOPE}\n",
        state.status().as_str(),
        state.failures,
        failed_names,
        blocked_names,
        optional_names,
        state.readiness_profile,
        state.report.display(),
        state.log_dir.display()
    );
    io::append_file(
        &state.report,
        &format!(
            "\n## Operator readiness summary\n\n- status: `{}`\n- required-gates-failed: `{}`\n- failed-gates: {}\n- blocked-gates: {}\n- optional-expensive-not-run: {}\n- readiness-profile: `{}`\n- report: `{}`\n- logs: `{}`\n- scope: {SUMMARY_SCOPE}\n",
            state.status().as_str(),
            state.failures,
            failed_names,
            blocked_names,
            optional_names,
            state.readiness_profile,
            state.report.display(),
            state.log_dir.display()
        ),
    )?;
    if let Some(path) = summary_json {
        emit_summary_json(state, path)?;
    }
    Ok(output)
}

fn join_or_none(items: &[String]) -> String {
    if items.is_empty() {
        "none".to_string()
    } else {
        items.join(", ")
    }
}

pub(super) fn emit_summary_json(state: &state::Rail, path: &std::path::Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        io::create_dir_all(parent)?;
    }
    let summary = SummaryJson {
        status: state.status(),
        required_gates_failed: state.failures,
        blocked_gates_count: state.blocked,
        failed_gates: state.failed_gates.clone(),
        blocked_gates: state.blocked_gates.clone(),
        optional_expensive_not_run: state.optional_expensive_exclusions.clone(),
        report: state.report.display().to_string(),
        logs: state.log_dir.display().to_string(),
        scope: SUMMARY_SCOPE.to_string(),
    };
    summary::validate_json(&summary)?;
    io::write_file(path, &(serde_json::to_string_pretty(&summary)? + "\n"))
}
