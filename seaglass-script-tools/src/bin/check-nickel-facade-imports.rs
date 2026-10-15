#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#[derive(Debug, Default)]
struct CliOptions {
    check: bool,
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

    let repo_root = match seaglass_script_tools::paths::current_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("error: {error}");
            return std::process::ExitCode::from(1);
        }
    };
    assert!(!repo_root.as_os_str().is_empty());
    assert!(repo_root.components().next().is_some());

    let check_result = match seaglass_script_tools::nickel_facade_imports::check(&repo_root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("error: {error}");
            return std::process::ExitCode::from(1);
        }
    };

    println!("facade findings: {}", check_result.findings.len());
    println!("unallowed findings: {}", check_result.unallowed.len());
    for finding in &check_result.unallowed {
        println!(
            "{}:{}: {} -> {}",
            finding.path, finding.line, finding.text, finding.owner
        );
    }

    if options.check && !check_result.is_success() {
        std::process::ExitCode::from(1)
    } else {
        std::process::ExitCode::SUCCESS
    }
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<CliOptions, String> {
    let mut options = CliOptions::default();
    for arg in args {
        match arg.as_str() {
            "--check" => options.check = true,
            "-h" | "--help" => return Err("help requested".to_owned()),
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    Ok(options)
}

fn print_usage() {
    eprintln!("usage: check-nickel-facade-imports [--check]");
}
