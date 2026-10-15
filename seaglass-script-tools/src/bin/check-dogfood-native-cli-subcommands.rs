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
                eprintln!("{error}");
                return std::process::ExitCode::FAILURE;
            }
        },
    };
    assert!(!repo_root.as_os_str().is_empty());
    assert!(repo_root.components().next().is_some());
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match seaglass_script_tools::dogfood_native_cli_subcommands::run(&repo_root, &args) {
        Ok(_) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            seaglass_script_tools::dogfood_native_cli_subcommands::exit_code_for_error(&error)
        }
    }
}
