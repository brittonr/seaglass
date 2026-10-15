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
                eprintln!("error: {error}");
                return std::process::ExitCode::from(1);
            }
        },
    };
    assert!(!repo_root.as_os_str().is_empty());
    assert!(repo_root.components().next().is_some());

    println!("=== Test harness failure-bundle self-test ===");
    match seaglass_script_tools::test::harness::failure::bundles::check(&repo_root) {
        Ok(report) => {
            for step in report.cargo_steps {
                println!("PASS {}: {}", step.label, step.command_display);
            }
            println!("test harness failure-bundle cargo steps passed");
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::from(1)
        }
    }
}
