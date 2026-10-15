#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

fn main() -> std::process::ExitCode {
    let repo_root = match seaglass_script_tools::paths::current_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("services retirement guard could not locate the repository: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let report = match seaglass_script_tools::architecture::services_retirement::check(&repo_root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("services retirement guard failed: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };

    for finding in &report.findings {
        let line = finding
            .line
            .map(|line| format!(":{line}"))
            .unwrap_or_default();
        eprintln!(
            "{}{} [{}]: {}",
            finding.path,
            line,
            finding.kind.label(),
            finding.text
        );
    }
    if report.is_success() {
        println!("services retirement guard: PASS");
        std::process::ExitCode::SUCCESS
    } else {
        eprintln!(
            "services retirement guard: FAIL ({} finding(s))",
            report.findings.len()
        );
        std::process::ExitCode::FAILURE
    }
}
