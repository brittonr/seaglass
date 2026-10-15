#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use seaglass_script_tools::paths;
use seaglass_script_tools::testid::contract;

const GENERAL_FAILURE_EXIT_CODE: u8 = 1;
const REGISTRY_MARKDOWN_FLAG: &str = "--registry-markdown";
const HELP_FLAG: &str = "--help";
const HELP_SHORT_FLAG: &str = "-h";
const USAGE: &str = "usage: check-testid-contract-rail [--registry-markdown]";

fn main() -> std::process::ExitCode {
    match run() {
        Ok(exit_code) => exit_code,
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::from(GENERAL_FAILURE_EXIT_CODE)
        }
    }
}

fn run() -> Result<std::process::ExitCode, Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args
        .iter()
        .any(|arg| arg == HELP_FLAG || arg == HELP_SHORT_FLAG)
    {
        println!("{USAGE}");
        return Ok(std::process::ExitCode::SUCCESS);
    }

    let registry = contract::default_registry();
    let allowances = contract::default_fragile_allowances();
    if args.iter().any(|arg| arg == REGISTRY_MARKDOWN_FLAG) {
        print!(
            "{}",
            contract::render_registry_markdown(&registry, &allowances)
        );
        return Ok(std::process::ExitCode::SUCCESS);
    }

    let repo_root = paths::current_repo_root()?;
    let facts = contract::scan_repo(&repo_root)?;
    let report = contract::validate_contract(&registry, &facts, &allowances);
    print!("{}", contract::render_report(&report));
    Ok(contract::script_exit_code(&report))
}
