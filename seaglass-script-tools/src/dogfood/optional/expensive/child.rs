use super::*;

pub(super) fn require_evidence_envs() -> Result<()> {
    let missing = [
        ("vm-app-matrix", VM_EVIDENCE_ENV),
        ("browser-matrix", BROWSER_EVIDENCE_ENV),
    ]
    .iter()
    .filter_map(|(_, env)| std::env::var_os(env).is_none().then_some(*env))
    .collect::<Vec<_>>();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(Error::MissingEvidenceEnv { missing })
    }
}

pub(super) fn run_gate(repo_root: &std::path::Path, gate: &'static str) -> Result<()> {
    run_gate_with_env(repo_root, gate, &[])
}

pub(super) fn run_gate_with_env(
    repo_root: &std::path::Path,
    gate: &'static str,
    envs: &[(&'static str, std::ffi::OsString)],
) -> Result<()> {
    let mut command = std::process::Command::new(repo_root.join(gate));
    command.current_dir(repo_root);
    for (key, value) in envs {
        command.env(key, value);
    }
    let status = command
        .status()
        .map_err(|source| Error::ChildGateSpawn { gate, source })?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::ChildGateFailed {
            gate,
            status: status.code(),
        })
    }
}
