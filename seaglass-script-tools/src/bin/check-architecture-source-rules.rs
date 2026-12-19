#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

fn main() -> std::process::ExitCode {
    let repo_root = match seaglass_script_tools::paths::current_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("architecture source rules could not locate the repository: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let report = match seaglass_script_tools::architecture::source_rules::check(&repo_root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("architecture source rules failed: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };

    for finding in &report.findings {
        eprintln!(
            "{}",
            seaglass_script_tools::architecture::source_rules::render_finding(finding)
        );
    }
    let boundary_guards = seaglass_script_tools::architecture::source_rules::boundary_guard_count();
    if report.is_success() {
        println!(
            "architecture source rules: PASS ({} file(s) scanned, {boundary_guards} boundary guard(s))",
            report.scanned_file_count
        );
        std::process::ExitCode::SUCCESS
    } else {
        eprintln!(
            "architecture source rules: FAIL ({} finding(s), {boundary_guards} boundary guard(s))",
            report.findings.len()
        );
        std::process::ExitCode::FAILURE
    }
}
