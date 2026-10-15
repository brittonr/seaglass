// FCIS: Imperative Shell — process exit, stderr output.

type Error = crate::cli::errors::Error;

const EXIT_GENERAL: i32 = 1;
const EXIT_MISSING_FILE: i32 = 2;
const EXIT_CONFIG: i32 = 3;
const EXIT_RUNTIME: i32 = 4;

/// Imperative shell: displays user-friendly error messages and exits with appropriate code.
pub fn display_error_and_exit(error: &Error) -> ! {
    eprintln!("Error: {error}");

    show_suggestions_if_recoverable(error);
    show_debug_info_if_enabled(error);

    let exit_code = determine_exit_code(error);
    std::process::exit(exit_code);
}

/// Imperative shell: prints recovery suggestions to stderr.
fn show_suggestions_if_recoverable(error: &Error) {
    if error.is_recoverable() {
        eprintln!("\nSuggestions:");
        for suggestion in error.suggestions() {
            eprintln!("  - {suggestion}");
        }
    }
}

/// Imperative shell: prints debug info to stderr if SEAGLASS_DEBUG env var is set.
fn show_debug_info_if_enabled(error: &Error) {
    if std::env::var("SEAGLASS_DEBUG").is_ok() {
        eprintln!(
            "\nDebug info: category={}, recoverable={}",
            error.category(),
            error.is_recoverable()
        );
    }
}

/// Functional core: maps error types to exit codes.
pub(crate) fn determine_exit_code(error: &Error) -> i32 {
    match error {
        Error::InputFileNotFound { .. } | Error::PipelineLoad { .. } => EXIT_MISSING_FILE,
        Error::PipelineConfig { .. }
        | Error::PipelineValidation { .. }
        | Error::InvalidArguments { .. }
        | Error::UnsupportedInputFormat { .. }
        | Error::ConfigParse { .. } => EXIT_CONFIG,
        Error::ExecutionFailure { .. }
        | Error::MemoryBudgetExceeded { .. }
        | Error::TypeInferenceFailed { .. }
        | Error::StreamingNotSupported { .. }
        | Error::ValidationReportFailed { .. } => EXIT_RUNTIME,
        Error::InputDataRead { .. }
        | Error::OutputWrite { .. }
        | Error::LoggingSetup { .. }
        | Error::CacheOperation { .. }
        | Error::Io { .. }
        | Error::JsonSerialization { .. } => EXIT_GENERAL,
    }
}

#[cfg(test)]
mod tests {
    const REQUESTED_MB: usize = 2;
    const LIMIT_MB: usize = 1;

    fn make_io_error() -> Box<dyn std::error::Error + Send + Sync> {
        Box::new(std::io::Error::other("test"))
    }

    #[test]
    fn missing_file_exit_code() {
        assert_eq!(
            super::determine_exit_code(&super::Error::InputFileNotFound {
                path: std::path::PathBuf::from("x")
            }),
            super::EXIT_MISSING_FILE
        );
        assert_eq!(
            super::determine_exit_code(&super::Error::PipelineLoad {
                path: std::path::PathBuf::from("x"),
                source: make_io_error()
            }),
            super::EXIT_MISSING_FILE
        );
    }

    #[test]
    fn config_exit_code() {
        assert_eq!(
            super::determine_exit_code(&super::Error::PipelineConfig { reason: "x".into() }),
            super::EXIT_CONFIG
        );
        assert_eq!(
            super::determine_exit_code(&super::Error::PipelineValidation {
                details: "x".into()
            }),
            super::EXIT_CONFIG
        );
        assert_eq!(
            super::determine_exit_code(&super::Error::InvalidArguments {
                message: "x".into()
            }),
            super::EXIT_CONFIG
        );
        assert_eq!(
            super::determine_exit_code(&super::Error::UnsupportedInputFormat {
                path: std::path::PathBuf::from("x")
            }),
            super::EXIT_CONFIG
        );
    }

    #[test]
    fn runtime_exit_code() {
        assert_eq!(
            super::determine_exit_code(&super::Error::ExecutionFailure {
                node_id: "n".into(),
                reason: "r".into()
            }),
            super::EXIT_RUNTIME
        );
        assert_eq!(
            super::determine_exit_code(&super::Error::MemoryBudgetExceeded {
                requested_mb: REQUESTED_MB,
                limit_mb: LIMIT_MB
            }),
            super::EXIT_RUNTIME
        );
        assert_eq!(
            super::determine_exit_code(&super::Error::TypeInferenceFailed {
                column: "c".into(),
                reason: "r".into()
            }),
            super::EXIT_RUNTIME
        );
        assert_eq!(
            super::determine_exit_code(&super::Error::StreamingNotSupported {
                reason: "sort".into()
            }),
            super::EXIT_RUNTIME
        );
        assert_eq!(
            super::determine_exit_code(&super::Error::ValidationReportFailed {
                reason: "r".into()
            }),
            super::EXIT_RUNTIME
        );
    }

    #[test]
    fn general_exit_code() {
        assert_eq!(
            super::determine_exit_code(&super::Error::InputDataRead {
                path: std::path::PathBuf::from("x"),
                source: make_io_error()
            }),
            super::EXIT_GENERAL
        );
        assert_eq!(
            super::determine_exit_code(&super::Error::OutputWrite {
                path: std::path::PathBuf::from("x"),
                source: make_io_error()
            }),
            super::EXIT_GENERAL
        );
        assert_eq!(
            super::determine_exit_code(&super::Error::LoggingSetup {
                path: std::path::PathBuf::from("x"),
                source: make_io_error()
            }),
            super::EXIT_GENERAL
        );
        assert_eq!(
            super::determine_exit_code(&super::Error::CacheOperation {
                operation: "r".into(),
                path: std::path::PathBuf::from("x"),
                source: make_io_error()
            }),
            super::EXIT_GENERAL
        );
        assert_eq!(
            super::determine_exit_code(&super::Error::Io {
                source: std::io::Error::other("x")
            }),
            super::EXIT_GENERAL
        );
    }
}
