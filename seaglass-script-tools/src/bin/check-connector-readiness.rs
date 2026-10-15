#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn run() -> seaglass_script_tools::connector_script_checks::Result<()> {
    let repo_root =
        seaglass_script_tools::paths::current_repo_root().map_err(|error| error.to_string())?;
    seaglass_script_tools::release_readiness_boundary_docs::check(&repo_root)
        .map_err(|error| error.to_string())?;
    seaglass_script_tools::connector_readiness_domains::check()?;
    println!("connector readiness gate passed");
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
