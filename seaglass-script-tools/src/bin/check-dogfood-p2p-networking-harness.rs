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

    let program = std::env::args()
        .next()
        .unwrap_or_else(|| "check-dogfood-p2p-networking-harness".to_owned());
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env_evidence =
        std::env::var_os("SEAGLASS_P2P_NETWORKING_EVIDENCE_DIR").map(std::path::PathBuf::from);

    let evidence_dir =
        match seaglass_script_tools::dogfood_p2p_networking_harness::parse_evidence_dir(
            &program,
            args,
            env_evidence,
        ) {
            Ok(evidence_dir) => evidence_dir,
            Err(error) => {
                eprintln!("{error}");
                return seaglass_script_tools::dogfood_p2p_networking_harness::exit_code_for_error(
                    &error,
                );
            }
        };

    match seaglass_script_tools::dogfood_p2p_networking_harness::check(&repo_root, &evidence_dir) {
        Ok(report) => {
            println!(
                "{}",
                seaglass_script_tools::dogfood_p2p_networking_harness::success_line(
                    &report.summary_path,
                )
            );
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            seaglass_script_tools::dogfood_p2p_networking_harness::exit_code_for_error(&error)
        }
    }
}
