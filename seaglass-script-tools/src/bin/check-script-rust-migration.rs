#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("script rust migration inventory failed: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let repo_root = seaglass_script_tools::paths::current_repo_root()?;
    let inventory_path = seaglass_script_tools::inventory::default_path(&repo_root);
    let inventory = seaglass_script_tools::inventory::read(&inventory_path)?;
    let check_result = seaglass_script_tools::inventory::validate(&repo_root, &inventory)?;

    println!(
        "script rust migration inventory passed: {} entries, {} rust-backed launchers, {} migrated, {} removed, {} non-runtime exceptions, {} tracked shell/python files",
        check_result.total_entries,
        check_result.compatibility_launchers,
        check_result.migrated,
        check_result.removed,
        check_result.non_runtime_exceptions,
        check_result.live_shell_or_python
    );

    Ok(())
}
