fn main() -> std::process::ExitCode {
    let repo_root = match seaglass_script_tools::paths::current_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("validation core boundary guard could not locate the repository: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let report =
        match seaglass_script_tools::architecture::validation_core_boundary::check(&repo_root) {
            Ok(report) => report,
            Err(error) => {
                eprintln!("validation core boundary guard failed: {error}");
                return std::process::ExitCode::FAILURE;
            }
        };

    for finding in &report.findings {
        eprintln!(
            "{}:{} [forbidden {}]",
            finding.path, finding.line, finding.token
        );
    }
    if !report.adapter_exists {
        eprintln!("seaglass-validation-polars/Cargo.toml [missing adapter owner]");
    }

    if report.is_success() {
        println!("validation core boundary guard: PASS");
        std::process::ExitCode::SUCCESS
    } else {
        eprintln!(
            "validation core boundary guard: FAIL ({} finding(s))",
            report.findings.len()
        );
        std::process::ExitCode::FAILURE
    }
}
