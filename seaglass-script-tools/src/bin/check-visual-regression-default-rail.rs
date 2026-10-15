#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const FAILURE_EXIT_CODE: i32 = 1;

fn main() {
    let repo_root = std::env::current_dir().unwrap_or_else(|error| {
        eprintln!("failed to resolve current directory: {error}");
        std::process::exit(FAILURE_EXIT_CODE);
    });
    let status =
        seaglass_script_tools::visual::regression::default::rail::run_check(&repo_root).map(|_| ());
    if let Err(error) = status {
        eprintln!("{error}");
        std::process::exit(FAILURE_EXIT_CODE);
    }
}
