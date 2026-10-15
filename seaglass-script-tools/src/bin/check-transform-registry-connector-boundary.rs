fn main() -> std::process::ExitCode {
    let repo_root = match seaglass_script_tools::paths::current_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!(
                "transform registry connector guard could not locate the repository: {error}"
            );
            return std::process::ExitCode::FAILURE;
        }
    };
    debug_assert!(repo_root.is_absolute());
    let report = match seaglass_script_tools::architecture::registry::connectors::boundary::check(
        &repo_root,
    ) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("transform registry connector guard failed: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };

    for finding in &report.findings {
        eprintln!(
            "{}:{} [{}: {}]",
            finding.path, finding.line, finding.token, finding.reason
        );
    }

    if report.is_success() {
        println!("transform registry connector boundary guard: PASS");
        std::process::ExitCode::SUCCESS
    } else {
        eprintln!(
            "transform registry connector boundary guard: FAIL ({} finding(s))",
            report.findings.len()
        );
        std::process::ExitCode::FAILURE
    }
}
