const DEFAULT_MANIFEST_PATH: &str = "docs/polars-feature-donor-rails.ncl";
const SUCCESS_EXIT_CODE: u8 = 0;
const FAILURE_EXIT_CODE: u8 = 1;
const USAGE_EXIT_CODE: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Validate,
    DryRunCommand,
    SelfTest,
    Help,
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(exit_code) => exit_code,
        Err(message) => {
            eprintln!("{message}");
            std::process::ExitCode::from(exit_code_for_error(&message))
        }
    }
}

fn run() -> Result<std::process::ExitCode, String> {
    let mode = parse_mode()?;
    match mode {
        Mode::Help => {
            print_help();
            Ok(std::process::ExitCode::from(SUCCESS_EXIT_CODE))
        }
        Mode::SelfTest => run_self_test_mode(),
        Mode::Validate => run_validate_mode(),
        Mode::DryRunCommand => run_dry_run_command_mode(),
    }
}

fn parse_mode() -> Result<Mode, String> {
    let mut mode = Mode::Validate;
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "--dry-run-command" => mode = Mode::DryRunCommand,
            "--self-test" => mode = Mode::SelfTest,
            "--help" | "-h" => mode = Mode::Help,
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    Ok(mode)
}

fn run_self_test_mode() -> Result<std::process::ExitCode, String> {
    let self_test_result = seaglass_script_tools::rail::polars::feature::donor::run_self_tests();
    println!(
        "{}",
        seaglass_script_tools::rail::polars::feature::donor::render_self_test_report(
            &self_test_result
        )
    );
    Ok(exit_from_success(self_test_result.is_success))
}

fn run_validate_mode() -> Result<std::process::ExitCode, String> {
    let manifest = load_manifest()?;
    let validation_result =
        seaglass_script_tools::rail::polars::feature::donor::validate_manifest(&manifest);
    println!(
        "{}",
        seaglass_script_tools::rail::polars::feature::donor::render_validation_report(
            &validation_result
        )
    );
    Ok(exit_from_success(validation_result.is_success()))
}

fn run_dry_run_command_mode() -> Result<std::process::ExitCode, String> {
    debug_assert!(!DEFAULT_MANIFEST_PATH.is_empty());

    let manifest = load_manifest()?;
    let validation_result =
        seaglass_script_tools::rail::polars::feature::donor::validate_manifest(&manifest);
    if validation_result.is_success() {
        println!(
            "{}",
            seaglass_script_tools::rail::polars::feature::donor::render_commands(
                &validation_result
            )
        );
    } else {
        eprintln!(
            "{}",
            seaglass_script_tools::rail::polars::feature::donor::render_validation_report(
                &validation_result
            )
        );
    }
    Ok(exit_from_success(validation_result.is_success()))
}

fn load_manifest(
) -> Result<seaglass_script_tools::rail::polars::feature::donor::RailManifest, String> {
    let root = repo_root()?;
    seaglass_script_tools::checked_view::export_nickel_json(&root, DEFAULT_MANIFEST_PATH).map_err(
        |error| {
            format!(
                "failed to export {DEFAULT_MANIFEST_PATH} from {}: {error}",
                root.display()
            )
        },
    )
}

fn repo_root() -> Result<std::path::PathBuf, String> {
    if let Some(root) = std::env::var_os("ROOT") {
        return Ok(std::path::PathBuf::from(root));
    }
    std::env::current_dir().map_err(|error| format!("failed to read current directory: {error}"))
}

fn exit_from_success(is_success: bool) -> std::process::ExitCode {
    if is_success {
        std::process::ExitCode::from(SUCCESS_EXIT_CODE)
    } else {
        std::process::ExitCode::from(FAILURE_EXIT_CODE)
    }
}

fn exit_code_for_error(message: &str) -> u8 {
    if message.starts_with("unknown argument") {
        USAGE_EXIT_CODE
    } else {
        FAILURE_EXIT_CODE
    }
}

fn print_help() {
    println!(
        "check-polars-feature-donor-rails\n\n\
         Validates docs/polars-feature-donor-rails.ncl before replaying donor-root rails.\n\n\
         Options:\n\
           --dry-run-command  print the metadata-derived command shape\n\
           --self-test        run in-memory positive and negative fixture checks\n\
           -h, --help         show this help\n"
    );
}
