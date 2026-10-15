fn main() -> std::process::ExitCode {
    let repo_root = match seaglass_script_tools::paths::current_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("viewmodel Polars boundary guard could not locate the repository: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    debug_assert!(repo_root.is_absolute());
    let report =
        match seaglass_script_tools::architecture::viewmodel::polars::boundary::check(&repo_root) {
            Ok(report) => report,
            Err(error) => {
                eprintln!("viewmodel Polars boundary guard failed: {error}");
                return std::process::ExitCode::FAILURE;
            }
        };
    debug_assert!(
        report.is_success()
            || !report.findings.is_empty()
            || !report.missing_owner_exports.is_empty()
    );

    for finding in &report.findings {
        eprintln!(
            "{}:{} [forbidden production {}]",
            finding.path, finding.line, finding.token
        );
    }
    for missing in &report.missing_owner_exports {
        eprintln!("seaglass-dataframe-model [missing owner export: {missing}]");
    }

    if report.is_success() {
        println!("viewmodel Polars boundary guard: PASS");
        std::process::ExitCode::SUCCESS
    } else {
        eprintln!(
            "viewmodel Polars boundary guard: FAIL ({} source finding(s), {} owner export gap(s))",
            report.findings.len(),
            report.missing_owner_exports.len()
        );
        std::process::ExitCode::FAILURE
    }
}
