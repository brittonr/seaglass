#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("synthetic data generator check failed: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let repo_root = match std::env::var_os("ROOT") {
        Some(root) => std::path::PathBuf::from(root),
        None => seaglass_script_tools::paths::current_repo_root()?,
    };
    let out_dir = match std::env::var_os("OUT_DIR") {
        Some(out_dir) => std::path::PathBuf::from(out_dir),
        None => seaglass_script_tools::synthetic::data::generator::default_out_dir(&repo_root),
    };
    let check_result =
        seaglass_script_tools::synthetic::data::generator::run_check(&repo_root, &out_dir)?;
    println!(
        "synthetic data generator check: pass ({})",
        check_result.summary_path
    );
    Ok(())
}
