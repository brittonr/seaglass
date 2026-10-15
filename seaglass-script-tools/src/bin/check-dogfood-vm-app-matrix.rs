#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    let repo_root = std::env::var_os("ROOT")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let args: Vec<String> = std::env::args().skip(1).collect();
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(args.iter().all(|arg| !arg.contains('\0')));
    match seaglass_script_tools::dogfood::vm::app::matrix::run(&repo_root, &args) {
        Ok(outcome) => {
            if let Some(line) =
                seaglass_script_tools::dogfood::vm::app::matrix::success_line(&outcome)
            {
                println!("{line}");
            }
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            seaglass_script_tools::dogfood::vm::app::matrix::exit_code_for_error(&error)
        }
    }
}
