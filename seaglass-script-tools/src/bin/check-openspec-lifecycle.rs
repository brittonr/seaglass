#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const MAX_CLI_ARGUMENTS: usize = 32;
const ARG_STEP: usize = 1;

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Lifecycle check failed: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let options = parse_args(std::env::args().skip(1))?;
    let check_result = seaglass_script_tools::openspec::lifecycle::check(&options)?;
    println!(
        "Lifecycle check passed: {} active change(s)",
        check_result.active_change_count()
    );
    Ok(())
}

fn parse_args(
    args: impl IntoIterator<Item = String>,
) -> Result<seaglass_script_tools::openspec::lifecycle::Options, Box<dyn std::error::Error>> {
    let args = args.into_iter().collect::<Vec<_>>();
    assert!(MAX_CLI_ARGUMENTS > 0);
    assert!(args.len() <= MAX_CLI_ARGUMENTS.saturating_add(1));
    if args.len() > MAX_CLI_ARGUMENTS {
        return Err(format!("too many arguments: max {MAX_CLI_ARGUMENTS}").into());
    }

    let mut repo_root = None;
    let mut should_skip_openspec_validate = false;
    let mut index = 0;

    while index < args.len() {
        let arg = &args[index];
        match arg.as_str() {
            "--root" => {
                index = index.saturating_add(ARG_STEP);
                let Some(root) = args.get(index) else {
                    return Err("--root requires a path".into());
                };
                if root.is_empty() {
                    return Err("--root requires a path".into());
                }
                repo_root = Some(std::path::PathBuf::from(root));
            }
            "--skip-openspec-validate" => should_skip_openspec_validate = true,
            "-h" | "--help" => {
                print_usage();
                std::process::exit(0);
            }
            unknown => return Err(format!("unknown argument: {unknown}").into()),
        }
        index = index.saturating_add(ARG_STEP);
    }

    Ok(seaglass_script_tools::openspec::lifecycle::Options {
        repo_root: repo_root.unwrap_or(seaglass_script_tools::paths::current_repo_root()?),
        skip_openspec_validate: should_skip_openspec_validate,
    })
}

fn print_usage() {
    println!(
        "Usage: scripts/check-openspec-lifecycle.sh [--root PATH] [--skip-openspec-validate]\n\n\
Validates the active OpenSpec queue:\n  - rejects .drain-state.md entries that point at archived or missing changes;\n  - validates every active change strictly;\n  - validates the full OpenSpec tree.\n\n\
--skip-openspec-validate is intended only for focused script fixtures that do not\nconstruct a full OpenSpec repository."
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_accepts_root_and_skip_flag() {
        let options = parse_args([
            "--root".to_string(),
            "/tmp/seaglass".to_string(),
            "--skip-openspec-validate".to_string(),
        ])
        .expect("valid arguments parse");

        assert_eq!(options.repo_root, std::path::PathBuf::from("/tmp/seaglass"));
        assert!(options.skip_openspec_validate);
    }

    #[test]
    fn parse_args_rejects_missing_root_value() {
        let error = parse_args(["--root".to_string()]).expect_err("missing root is rejected");

        assert!(error.to_string().contains("--root requires a path"));
        assert!(!error.to_string().contains("unknown argument"));
    }

    #[test]
    fn parse_args_rejects_argument_overflow() {
        let args = std::iter::repeat_n(
            "--skip-openspec-validate".to_string(),
            MAX_CLI_ARGUMENTS.saturating_add(ARG_STEP),
        )
        .collect::<Vec<_>>();
        let error = parse_args(args).expect_err("argument cap is enforced");

        assert!(error.to_string().contains("too many arguments"));
        assert!(error.to_string().contains(&MAX_CLI_ARGUMENTS.to_string()));
    }
}
