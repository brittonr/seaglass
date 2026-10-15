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
    let args = std::env::args().skip(1).collect::<Vec<_>>();

    match seaglass_script_tools::dogfood_browser_visual_editor::run(&repo_root, &args) {
        Ok(_) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            seaglass_script_tools::dogfood_browser_visual_editor::exit_code_for_error(&error)
        }
    }
}
