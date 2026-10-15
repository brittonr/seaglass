#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const FAILURE_EXIT_CODE: u8 = 1;
const PROFILE_FLAG: &str = "--profile";
const OPT_IN_FLAG: &str = "--opt-in";
const RECEIPT_FLAG: &str = "--receipt";
const CACHE_ROOT_FLAG: &str = "--cache-root";
const LIST_FLAG: &str = "--list";
const HELP_FLAG: &str = "--help";
const HELP_SHORT_FLAG: &str = "-h";
const USAGE: &str = "usage: run-benchmark-scale-rail [--list] [--profile ID --opt-in --receipt PATH] [--cache-root PATH]";

#[derive(Debug, Default)]
struct Options {
    profile: Option<String>,
    opt_in: bool,
    receipt: Option<std::path::PathBuf>,
    cache_root: Option<std::path::PathBuf>,
    list: bool,
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("benchmark scale rail error: {error}");
            std::process::ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args
        .iter()
        .any(|arg| arg == HELP_FLAG || arg == HELP_SHORT_FLAG)
    {
        println!("{USAGE}");
        return Ok(());
    }
    let options = parse_options(&args)?;
    let repo_root = seaglass_script_tools::paths::current_repo_root()?;
    let catalog = seaglass_script_tools::benchmark::scale::shell::load_catalog(&repo_root)?;
    if options.list {
        for profile in catalog.profiles {
            println!("{}\t{}", profile.id, profile.dataset);
        }
        return Ok(());
    }
    match seaglass_script_tools::benchmark::scale::core::decide_admission(
        options.profile.is_some(),
        options.opt_in,
    )? {
        seaglass_script_tools::benchmark::scale::core::AdmissionDecision::Dormant => {
            println!("benchmark scale rails dormant: explicit --profile and --opt-in required");
            Ok(())
        }
        seaglass_script_tools::benchmark::scale::core::AdmissionDecision::Execute => {
            let profile = options
                .profile
                .as_deref()
                .ok_or("missing profile after admission")?;
            let receipt_path = options
                .receipt
                .as_deref()
                .ok_or("--receipt is required for an admitted scale run")?;
            let receipt = seaglass_script_tools::benchmark::scale::shell::run_profile(
                seaglass_script_tools::benchmark::scale::shell::RunRequest {
                    repo_root: &repo_root,
                    profile_id: profile,
                    cache_root: options.cache_root.as_deref(),
                    receipt_path,
                },
            )?;
            println!("{}", serde_json::to_string_pretty(&receipt)?);
            Ok(())
        }
    }
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            PROFILE_FLAG => {
                index = index.checked_add(1).ok_or("argument index overflow")?;
                options.profile = Some(required_value(args, index, PROFILE_FLAG)?);
            }
            RECEIPT_FLAG => {
                index = index.checked_add(1).ok_or("argument index overflow")?;
                options.receipt = Some(std::path::PathBuf::from(required_value(
                    args,
                    index,
                    RECEIPT_FLAG,
                )?));
            }
            CACHE_ROOT_FLAG => {
                index = index.checked_add(1).ok_or("argument index overflow")?;
                options.cache_root = Some(std::path::PathBuf::from(required_value(
                    args,
                    index,
                    CACHE_ROOT_FLAG,
                )?));
            }
            OPT_IN_FLAG => options.opt_in = true,
            LIST_FLAG => options.list = true,
            other => return Err(format!("unknown argument `{other}`; {USAGE}")),
        }
        index = index.checked_add(1).ok_or("argument index overflow")?;
    }
    Ok(options)
}

fn required_value(args: &[String], index: usize, flag: &str) -> Result<String, String> {
    args.get(index)
        .filter(|value| !value.is_empty())
        .cloned()
        .ok_or_else(|| format!("{flag} requires a value"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_arguments_keep_scale_rails_dormant() {
        let options = parse_options(&[]).expect("empty arguments should parse");
        assert!(options.profile.is_none());
        assert!(!options.opt_in);
        assert!(options.receipt.is_none());
    }

    #[test]
    fn admitted_arguments_parse_explicitly() {
        let args = [
            PROFILE_FLAG.to_string(),
            "small".to_string(),
            OPT_IN_FLAG.to_string(),
            RECEIPT_FLAG.to_string(),
            "receipt.json".to_string(),
        ];
        let options = parse_options(&args).expect("explicit scale arguments should parse");
        assert_eq!(options.profile.as_deref(), Some("small"));
        assert!(options.opt_in);
        assert_eq!(
            options.receipt.as_deref(),
            Some(std::path::Path::new("receipt.json"))
        );
    }

    #[test]
    fn missing_value_and_unknown_argument_fail_closed() {
        assert!(parse_options(&[PROFILE_FLAG.to_string()]).is_err());
        assert!(parse_options(&["--unknown".to_string()]).is_err());
    }
}
