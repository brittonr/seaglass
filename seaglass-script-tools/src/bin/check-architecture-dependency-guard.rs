#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "architecture guard CLI shell captures arguments and the repository directory before deterministic evaluation"
    )
)]
#[path = "../architecture/dependency_guard.rs"]
mod dependency_guard;

#[derive(Debug, Default)]
struct CliOptions {
    check: bool,
    check_selected: bool,
}

fn main() -> std::process::ExitCode {
    let options = match parse_args(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("error: {error}");
            print_usage();
            return std::process::ExitCode::from(2);
        }
    };

    match run(options) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("architecture dependency guard failed: {error}");
            std::process::ExitCode::from(1)
        }
    }
}

// r[impl testing.architecture-dependency-enforcement-completion]
fn run(options: CliOptions) -> Result<(), Box<dyn std::error::Error>> {
    let repo_root = current_repo_root()?;
    let report = dependency_guard::check(&repo_root)?;
    print!("{}", dependency_guard::render_report(&report));

    if options.check && !report.is_success() {
        return Err(format!(
            "{} unallowlisted architecture edge(s)",
            report.unallowlisted().len()
        )
        .into());
    }

    if options.check_selected {
        let policy_issues = dependency_guard::selected_policy_issues(
            &report,
            dependency_guard::selected_boundary_budgets(),
        );
        if !policy_issues.is_empty() {
            for issue in &policy_issues {
                eprintln!("selected architecture policy issue: {issue}");
            }
            return Err(format!(
                "{} selected architecture policy bypass(es)",
                policy_issues.len()
            )
            .into());
        }

        let budget_report = dependency_guard::selected_budget_report(&report);
        if !budget_report.is_success() {
            return Err(format!(
                "{} selected architecture budget regression(s)",
                budget_report.regression_count()
            )
            .into());
        }
    }

    Ok(())
}

fn current_repo_root() -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let start = std::env::current_dir()?;
    for candidate in start.ancestors() {
        if candidate.join("Cargo.toml").is_file()
            && candidate.join("scripts").is_dir()
            && candidate.join(".cairn").is_dir()
        {
            return Ok(candidate.to_path_buf());
        }
    }

    Err(format!("could not find repository root from {}", start.display()).into())
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<CliOptions, String> {
    let mut options = CliOptions::default();
    for arg in args {
        match arg.as_str() {
            "--check" => options.check = true,
            "--check-selected" => options.check_selected = true,
            "-h" | "--help" => return Err("help requested".to_string()),
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    Ok(options)
}

fn print_usage() {
    eprintln!("usage: check-architecture-dependency-guard [--check] [--check-selected]");
}
