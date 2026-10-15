#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_script_tools::cairn::policy::cli::compatibility as cairn_policy_cli_compatibility;
use seaglass_script_tools::paths;

const HELP: &str = "Usage:\n  cargo run --quiet -p seaglass-script-tools --bin check-cairn-policy-cli-compatibility -- --inspect [--root PATH]\n  cargo run --quiet -p seaglass-script-tools --bin check-cairn-policy-cli-compatibility -- validate [--root PATH]\n  cargo run --quiet -p seaglass-script-tools --bin check-cairn-policy-cli-compatibility -- --self-test\n\nDefaults to the repo-compatible `cairn` on PATH. Set CAIRN_BIN only for an explicitly compatible binary.";
const INSPECT_MODE: &str = "--inspect";
const SELF_TEST_MODE: &str = "--self-test";
const VALIDATE_MODE: &str = "validate";
const ROOT_ARG: &str = "--root";
const ROOT_WINDOW_LEN: usize = 2;

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    debug_assert_eq!(ROOT_WINDOW_LEN, 2);
    debug_assert!(args.iter().all(|arg| !arg.contains('\0')));

    let mode = args.first().map(String::as_str).unwrap_or(INSPECT_MODE);
    if matches!(mode, "-h" | "--help") {
        println!("{HELP}");
        return Ok(());
    }
    if mode == SELF_TEST_MODE {
        cairn_policy_cli_compatibility::self_test().map_err(|error| error.to_string())?;
        println!("cairn policy cli compatibility self-test passed");
        return Ok(());
    }

    let repo_root = repo_root_from_args(&args)?;
    if mode == VALIDATE_MODE {
        let validation =
            cairn_policy_cli_compatibility::run_repo_compatible_cairn_validate(&repo_root)
                .map_err(|error| error.to_string())?;
        if !validation.stdout.trim().is_empty() {
            println!("{}", validation.stdout.trim_end());
        }
        if !validation.stderr.trim().is_empty() {
            eprintln!("{}", validation.stderr.trim_end());
        }
        println!("{}", validation.evidence.to_json());
        return Ok(());
    }
    if mode == INSPECT_MODE {
        let evidence = cairn_policy_cli_compatibility::inspect_repo_compatibility(&repo_root)
            .map_err(|error| error.to_string())?;
        println!("{}", evidence.to_json());
        return Ok(());
    }
    Err(format!("unknown mode: {mode}\n{HELP}"))
}

fn repo_root_from_args(args: &[String]) -> Result<std::path::PathBuf, String> {
    if let Some(root) = args.windows(ROOT_WINDOW_LEN).find_map(root_value_from_pair) {
        return Ok(std::path::PathBuf::from(root));
    }
    paths::current_repo_root().map_err(|error| error.to_string())
}

fn root_value_from_pair(pair: &[String]) -> Option<String> {
    if pair.first().is_some_and(|arg| arg == ROOT_ARG) {
        return pair.get(1).cloned();
    }
    None
}
