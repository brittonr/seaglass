const USAGE_SERVE_APP: &str = "Build and serve the Seaglass app.\n\nUsage:\n  ./scripts/serve-app.sh\n  ./scripts/serve-app.sh --skip-build\n  ./scripts/serve-app.sh --rebuild\n  ./scripts/serve-app.sh --daemon\n  ./scripts/serve-app.sh --stop\n";
const APP_PIDFILE: &str = "/tmp/seaglass-serve.pids";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Message(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("command {program} failed with status {status}")]
    CommandFailed { program: String, status: i32 },
}

type Result<T> = std::result::Result<T, Error>;

fn exit_for(err: &Error) -> i32 {
    let failure = match err {
        Error::CommandFailed { status, .. } => {
            policy::ExitFailure::CommandFailed { status: *status }
        }
        Error::Message(message) => policy::ExitFailure::Message { message },
        Error::Io(_) => policy::ExitFailure::Other,
    };
    match policy::classify_exit(policy::ExitRequest::failure(failure)) {
        Ok(decision) => decision.exit_code,
        Err(_) => policy::GENERAL_FAILURE_EXIT_CODE,
    }
}

pub fn run_and_exit(result: Result<()>) -> ! {
    match result {
        Ok(()) => std::process::exit(policy::SUCCESS_EXIT_CODE),
        Err(err) => {
            let exit_code = exit_for(&err);
            eprintln!("{err}");
            std::process::exit(exit_code);
        }
    }
}

fn project_root() -> Result<std::path::PathBuf> {
    crate::paths::current_repo_root().map_err(|err| Error::Message(err.to_string()))
}

fn command_status(mut command: std::process::Command) -> Result<()> {
    let program = command.get_program().to_string_lossy().to_string();
    let status = command.status()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::CommandFailed {
            program,
            status: status.code().unwrap_or(1),
        })
    }
}

fn command_status_in(repo: &std::path::Path, program: &str, args: &[&str]) -> Result<()> {
    let mut command = std::process::Command::new(program);
    command.current_dir(repo).args(args);
    command_status(command)
}

fn self_test(name: &str) -> bool {
    if std::env::args().any(|arg| arg == "--self-test") {
        println!("{name} self-test ok");
        true
    } else {
        false
    }
}

fn command_exists(name: &str) -> bool {
    std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {} >/dev/null 2>&1", shell_quote(name)))
        .status()
        .is_ok_and(|status| status.success())
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[path = "wrappers/browser.rs"]
mod browser;
#[path = "wrappers/bundle.rs"]
mod bundle;
#[path = "wrappers/commands.rs"]
mod commands;
#[path = "wrappers/css.rs"]
mod css;
#[path = "wrappers/evidence.rs"]
mod evidence;
#[path = "wrappers/octet.rs"]
mod octet;
#[path = "wrappers/policy.rs"]
pub mod policy;

pub use browser::serve_app_main;
pub use bundle::build_wasm_optimized_main;
pub use commands::{
    generate_constants_main, run_bombadil_main, update_visual_baselines_main,
    visual_regression_main,
};
pub use css::replace_inline_styles_main;
pub use evidence::{
    capture_browser_matrix_main, capture_p2p_networking_main, capture_vm_app_matrix_main,
};
pub fn octet_check_main() -> Result<()> {
    octet::check_main()
}

#[cfg(test)]
#[path = "wrappers/tests.rs"]
mod tests;
