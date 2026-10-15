#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const HELP: &str = "Usage:\n  cargo run --quiet -p seaglass-script-tools --bin check-connector-promotion-cairn-template -- [--root PATH]\n  cargo run --quiet -p seaglass-script-tools --bin check-connector-promotion-cairn-template -- --self-test";
const SELF_TEST_ARG: &str = "--self-test";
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

    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "-h" | "--help"))
    {
        println!("{HELP}");
        return Ok(());
    }
    if args.iter().any(|arg| arg == SELF_TEST_ARG) {
        seaglass_script_tools::connector_promotion_cairn_template::self_test()
            .map_err(|error| error.to_string())?;
        println!("connector promotion Cairn template self-test passed");
        return Ok(());
    }
    let repo_root = repo_root_from_args(&args)?;
    let check_result = seaglass_script_tools::connector_promotion_cairn_template::check(&repo_root)
        .map_err(|error| error.to_string())?;
    println!(
        "{}: template={} connectors={}",
        seaglass_script_tools::connector_promotion_cairn_template::success_message(),
        check_result.template_path,
        check_result.connector_count
    );
    Ok(())
}

fn repo_root_from_args(args: &[String]) -> Result<std::path::PathBuf, String> {
    if let Some(root) = args.windows(ROOT_WINDOW_LEN).find_map(root_value_from_pair) {
        return Ok(std::path::PathBuf::from(root));
    }
    seaglass_script_tools::paths::current_repo_root().map_err(|error| error.to_string())
}

fn root_value_from_pair(pair: &[String]) -> Option<String> {
    if pair.first().is_some_and(|arg| arg == ROOT_ARG) {
        return pair.get(1).cloned();
    }
    None
}
