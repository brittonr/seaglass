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

    match seaglass_script_tools::dogfood_native_rpc::run(&repo_root, &args) {
        Ok(_) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            seaglass_script_tools::dogfood_native_rpc::exit_code_for_error(&error)
        }
    }
}
