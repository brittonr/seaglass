#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

fn main() -> std::process::ExitCode {
    let repo_root = match seaglass_script_tools::paths::current_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("agent text check could not locate the repository: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let report = match seaglass_script_tools::agent_text::check(&repo_root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("agent text check failed: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };

    for finding in &report.findings {
        eprintln!(
            "{}",
            seaglass_script_tools::agent_text::render_finding(finding)
        );
    }
    if report.is_success() {
        println!(
            "agent text check: PASS ({} instruction file(s), {} markdown file(s))",
            report.instruction_file_count, report.markdown_file_count
        );
        std::process::ExitCode::SUCCESS
    } else {
        eprintln!(
            "agent text check: FAIL ({} finding(s))",
            report.findings.len()
        );
        std::process::ExitCode::FAILURE
    }
}
