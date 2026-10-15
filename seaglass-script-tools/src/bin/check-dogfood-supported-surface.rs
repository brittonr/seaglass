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

    match seaglass_script_tools::dogfood_supported_surface::check(&repo_root, true) {
        Ok(report) => {
            println!(
                "dogfood supported-surface matrix ok: {} rows, {} supported",
                report.row_count, report.supported_count
            );
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
