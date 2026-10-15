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
        !seaglass_script_tools::release_readiness_boundary_docs::success_message().is_empty()
    );

    let result = if should_write {
        seaglass_script_tools::release_readiness_boundary_docs::write(&repo_root)
    } else {
        seaglass_script_tools::release_readiness_boundary_docs::check(&repo_root)
    };
    match result {
        Ok(report) => {
            println!(
                "{}: connectors={} verification_rails={}",
                seaglass_script_tools::release_readiness_boundary_docs::success_message(),
                report.connector_count,
                report.verification_rail_count
            );
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::from(1)
        }
    }
}
