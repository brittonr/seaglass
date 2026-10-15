#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    let repo_root = match std::env::var_os("ROOT") {
        Some(root) => std::path::PathBuf::from(root),
        None => match seaglass_script_tools::paths::current_repo_root() {
            Ok(root) => root,
            Err(error) => {
                eprintln!("error: {error}");
                return std::process::ExitCode::FAILURE;
            }
        },
    };
    assert!(!repo_root.as_os_str().is_empty());
    assert!(repo_root.components().next().is_some());

    if let Err(error) = seaglass_script_tools::dogfood_p2p_networking_boundary::check(&repo_root) {
        eprintln!("error: {error}");
        return std::process::ExitCode::FAILURE;
    }

    println!(
        "{}",
        seaglass_script_tools::dogfood_p2p_networking_boundary::success_message()
    );

    if let Some(evidence_dir) = std::env::var_os("SEAGLASS_P2P_NETWORKING_EVIDENCE_DIR") {
        let status = std::process::Command::new(
            repo_root.join("scripts/check-dogfood-p2p-networking-harness.sh"),
        )
        .arg("--evidence-dir")
        .arg(evidence_dir)
        .current_dir(&repo_root)
        .status();
        match status {
            Ok(status) if status.success() => {}
            Ok(status) => return std::process::ExitCode::from(harness_exit_code(status.code())),
            Err(error) => {
                eprintln!("error: failed to run p2p harness gate: {error}");
                return std::process::ExitCode::FAILURE;
            }
        }
    }

    std::process::ExitCode::SUCCESS
}

fn harness_exit_code(status: Option<i32>) -> u8 {
    let Some(status) = status else {
        return 1;
    };

    match u8::try_from(status) {
        Ok(code) => code,
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn harness_exit_code_preserves_valid_code() {
        assert_eq!(super::harness_exit_code(Some(127)), 127);
        assert_ne!(super::harness_exit_code(Some(127)), 1);
    }

    #[test]
    fn harness_exit_code_falls_back_for_missing_or_invalid_code() {
        assert_eq!(super::harness_exit_code(None), 1);
        assert_eq!(super::harness_exit_code(Some(-1)), 1);
        assert_eq!(super::harness_exit_code(Some(256)), 1);
    }
}
