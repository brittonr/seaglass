#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("output path authority check failed: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let repo_root = seaglass_script_tools::paths::current_repo_root()?;
    assert!(!repo_root.as_os_str().is_empty());
    assert!(repo_root.components().next().is_some());
    let check_result = seaglass_script_tools::output_path_authority::check(&repo_root)?;

    if check_result.is_success() {
        println!("Output path authority check passed ✓");
        return Ok(());
    }

    for finding in &check_result.findings {
        println!(
            "{}:{} {} -> {}",
            finding.path, finding.line_number, finding.reason, finding.line
        );
    }
    println!();
    println!(
        "ERROR: {} raw output path authority issue(s) found.",
        check_result.findings.len()
    );
    println!("Use TrustedOutputPath or an existing authority wrapper before writing outputs.");

    Err("raw output path authority regressions found".into())
}
