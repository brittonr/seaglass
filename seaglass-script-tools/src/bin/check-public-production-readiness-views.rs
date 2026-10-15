#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    let should_write =
        match seaglass_script_tools::checked_view::parse_write_mode(std::env::args().skip(1)) {
            Ok(should_write) => should_write,
            Err(error) => {
                eprintln!("error: {error}");
                return std::process::ExitCode::from(1);
            }
        };
    let repo_root = match std::env::var_os("ROOT") {
        Some(root) => std::path::PathBuf::from(root),
        None => match seaglass_script_tools::paths::current_repo_root() {
            Ok(root) => root,
            Err(error) => {
                eprintln!("error: {error}");
                return std::process::ExitCode::from(1);
            }
        },
    };
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(
        !seaglass_script_tools::public_production_readiness_views::success_message().is_empty()
    );

    let result = if should_write {
        seaglass_script_tools::public_production_readiness_views::write(&repo_root)
    } else {
        seaglass_script_tools::public_production_readiness_views::check(&repo_root)
    };
    match result {
        Ok(report) => {
            println!(
                "{}: evidence_families={} non_substitution_inputs={}",
                seaglass_script_tools::public_production_readiness_views::success_message(),
                report.evidence_family_count,
                report.non_substitution_input_count
            );
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::from(1)
        }
    }
}
