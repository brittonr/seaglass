#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const FAILURE_EXIT_CODE: u8 = 1;

fn main() -> std::process::ExitCode {
    let repo_root = match seaglass_script_tools::paths::current_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("error: {error}");
            return std::process::ExitCode::from(FAILURE_EXIT_CODE);
        }
    };
    assert!(!repo_root.as_os_str().is_empty());
    assert!(repo_root.components().next().is_some());

    println!("=== WASM shell harness ===");
    match seaglass_script_tools::wasm::shell::harness::check(&repo_root) {
        Ok(report) => {
            println!("harness: {}", report.harness_dir.display());
            for step in report.steps {
                println!("PASS {}: {}", step.label, step.command_display);
            }
            println!("WASM shell harness passed");
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}
