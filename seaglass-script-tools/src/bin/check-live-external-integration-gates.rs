#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() {
    let repo_root = std::env::current_dir().unwrap_or_else(|error| {
        eprintln!("failed to resolve current directory: {error}");
        std::process::exit(1);
    });
    let status =
        seaglass_script_tools::live_external_integration_gates::run_check(&repo_root).map(|_| ());
    if let Err(error) = status {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
