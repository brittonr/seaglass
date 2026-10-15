use super::*;

pub(super) enum GateKind {
    Clean { allow_dirty: bool },
    Command(state::GateCommand),
    HeadlessFixture { cargo_target_dir: String },
}

pub(super) fn run(
    repo_root: &std::path::Path,
    state: &mut state::Rail,
    name: &str,
    gate: GateKind,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!name.is_empty());

    let slug = io::slugify(name);
    let log = state.log_dir.join(format!("{slug}.log"));
    println!("==> {name}");
    io::append_file(
        &state.report,
        &format!(
            "### {name}\n\n- command: `{}`\n- log: `{}`\n\n",
            command_display(&gate),
            log.display()
        ),
    )?;
    let result = run_kind(repo_root, &gate, &log);
    match result {
        Ok(()) => {
            io::append_file(&state.report, "- result: pass\n\n")?;
            println!("PASS {name}");
        }
        Err(status) if status == 127 => {
            io::append_gate_failure(state, name, status, &log, true)?;
        }
        Err(status) => {
            io::append_gate_failure(state, name, status, &log, false)?;
        }
    }
    Ok(())
}

fn command_display(gate: &GateKind) -> String {
    match gate {
        GateKind::Clean { .. } => "clean worktree unless --allow-dirty is set".to_string(),
        GateKind::Command(command) => command.display(),
        GateKind::HeadlessFixture { .. } => "audit-receipts fixture via seaglass-run".to_string(),
    }
}

fn run_kind(
    repo_root: &std::path::Path,
    gate: &GateKind,
    log: &std::path::Path,
) -> std::result::Result<(), i32> {
    match gate {
        GateKind::Clean { allow_dirty } => run_clean(repo_root, *allow_dirty, log),
        GateKind::Command(command) => run_external(repo_root, command, log),
        GateKind::HeadlessFixture { cargo_target_dir } => {
            headless::run(repo_root, cargo_target_dir, log)
        }
    }
}

fn run_clean(
    repo_root: &std::path::Path,
    allow_dirty: bool,
    log: &std::path::Path,
) -> std::result::Result<(), i32> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!log.as_os_str().is_empty());

    let status_output = std::process::Command::new("git")
        .args(["status", "--short", "--branch"])
        .current_dir(repo_root)
        .output()
        .map_err(|_| 127)?;
    io::write_process_output(log, &status_output.stdout, &status_output.stderr).map_err(|_| 1)?;
    if allow_dirty {
        return Ok(());
    }
    let porcelain = std::process::Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(repo_root)
        .output()
        .map_err(|_| 127)?;
    if porcelain.stdout.is_empty() {
        Ok(())
    } else {
        io::append_raw(log, &porcelain.stdout, &porcelain.stderr).map_err(|_| 1)?;
        Err(1)
    }
}

fn run_external(
    repo_root: &std::path::Path,
    command: &state::GateCommand,
    log: &std::path::Path,
) -> std::result::Result<(), i32> {
    let mut process = std::process::Command::new(&command.program);
    process.args(&command.args).current_dir(repo_root);
    for (key, value) in &command.env {
        process.env(key, value);
    }
    let output = process.output().map_err(|_| 127)?;
    io::write_process_output(log, &output.stdout, &output.stderr).map_err(|_| 1)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(output.status.code().unwrap_or(1))
    }
}
