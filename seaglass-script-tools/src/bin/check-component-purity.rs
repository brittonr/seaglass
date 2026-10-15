#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("component purity check failed: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let repo_root = seaglass_script_tools::paths::current_repo_root()?;
    assert!(!repo_root.as_os_str().is_empty());
    assert!(repo_root.components().next().is_some());
    let check_result = seaglass_script_tools::component_purity::check(&repo_root)?;

    println!("=== Component Purity Check ===");
    println!();

    for check in &check_result.checks {
        println!("{}", check.name);
        if check.is_success() {
            println!("  PASS");
        } else {
            println!("  FAIL: {}:", check.description);
            for finding in &check.findings {
                println!("{}:{}:{}", finding.path, finding.line_number, finding.line);
            }
        }
        println!();
    }

    if check_result.is_success() {
        println!("All checks passed.");
        return Ok(());
    }

    println!("{} check(s) failed.", check_result.failed_checks());
    Err(format!(
        "{} component purity check(s) failed",
        check_result.failed_checks()
    )
    .into())
}
