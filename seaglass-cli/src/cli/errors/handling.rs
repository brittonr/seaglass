// FCIS: Imperative Shell — process exit, stderr output.

type Error = crate::cli::errors::Error;

const EXIT_GENERAL: i32 = 1;
const EXIT_MISSING_FILE: i32 = 2;
const EXIT_DIFF_DRIFT: i32 = 2;
const EXIT_CONFIG: i32 = 3;
const EXIT_RUNTIME: i32 = 4;

/// Log target carrying the final failure to `--log-file` without echoing it on the console.
///
/// The message already goes to stderr; an archived log for a failed run otherwise held only
/// load and plan lines, with no sign of what went wrong.
pub const ERROR_LOG_TARGET: &str = "seaglass_cli::error";

/// Imperative shell: displays user-friendly error messages and exits with appropriate code.
pub fn display_error_and_exit(error: &Error) -> ! {
    // Pipeline metadata (node ids, transformation types, columns) reaches text in loader,
    // graph, and contract errors; escape control characters so a newline in a name cannot
    // start a forged `Error:` or log line. A trailing `Hint:` is the one intentional line
    // break, so it stays a line.
    let error_text = display_message(error);
    let message = escape_error_message(&error_text);
    eprintln!("Error: {message}");
    // Only when the log destination passed admission: a rejected `--log-file` that aliases a
    // declared input must stay byte-identical, so this write would corrupt it.
    if crate::cli::logging::log_destination_admitted() {
        tracing::error!(target: ERROR_LOG_TARGET, "{message}");
    }

    show_suggestions_if_recoverable(error);
    show_debug_info_if_enabled(error);

    let exit_code = determine_exit_code(error);
    std::process::exit(exit_code);
}

/// Add the hint an output-write failure needs before the generic error printer sees it.
///
/// Artifact writes (`--save-sg`, validation reports, `convert` output) do not create missing
/// parents, but their `OutputWrite` source is a bare OS error, so the operator only saw
/// `No such file or directory` after the pipeline had already run.
pub(crate) fn display_message(error: &Error) -> String {
    let mut message = error.to_string();
    debug_assert_ne!(message, "");
    let source = match error {
        Error::OutputWrite { source, .. }
        | Error::RunReportWrite { source, .. }
        | Error::AuditReceiptWrite { source, .. } => Some(source.to_string()),
        _ => None,
    };
    let source = source.as_deref().unwrap_or_default();
    if source.contains("No such file or directory")
        || source.contains("cannot open output parent directory")
    {
        message.push_str(
            "\nHint: create the output file's parent directory first; only --log-file and \
             generate-data create missing parents",
        );
    } else if source.contains("not a directory") || source.contains("Not a directory") {
        message
            .push_str("\nHint: the artifact's parent is a file; choose a path under a directory");
    }
    debug_assert_ne!(message, "");
    message
}

/// Escape control characters in an error message while keeping the one structural
/// `\nHint: ` line break (the hint is appended last, so the final occurrence is the
/// structural one even when metadata contains the same text).
pub(crate) fn escape_error_message(text: &str) -> String {
    const HINT_BREAK: &str = "\nHint: ";
    debug_assert_ne!(HINT_BREAK, "");
    // A source diagnostic (Nickel's codespan snippet, marked by its `┌─` location line)
    // keeps its lines, indented so none starts at column 0 like a new `Error:` or log
    // record. Any other message escapes newlines too: there they come from data values
    // (node ids, paths) that must stay on one line.
    let diagnostic = text.contains("┌─");
    let escape = |part: &str| -> String {
        if !diagnostic {
            return crate::cli::results::console::escape_control_chars(part).into_owned();
        }
        part.trim_end()
            .split('\n')
            .map(|line| {
                crate::cli::results::console::escape_control_chars(line.trim_end()).into_owned()
            })
            .collect::<Vec<_>>()
            .join("\n  ")
    };
    let rendered = match text.rfind(HINT_BREAK) {
        Some(at) => format!(
            "{}{HINT_BREAK}{}",
            escape(&text[..at]),
            escape(&text[at + HINT_BREAK.len()..])
        ),
        None => escape(text),
    };
    debug_assert!(text.is_empty() || !rendered.is_empty());
    rendered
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
        Error::DiffDriftDetected { .. } => EXIT_DIFF_DRIFT,
        Error::PipelineConfig { .. }
        | Error::PipelineValidation { .. }
        | Error::InvalidArguments { .. }
        | Error::OutputExists { .. }
        | Error::InvalidRuntimeOptions { .. }
        | Error::UnsupportedInputFormat { .. }
        | Error::ConfigParse { .. } => EXIT_CONFIG,
        Error::ExecutionFailure { .. }
        | Error::MemoryBudgetExceeded { .. }
        | Error::TypeInferenceFailed { .. }
        | Error::StreamingNotSupported { .. }
        | Error::ValidationReportFailed { .. } => EXIT_RUNTIME,
        Error::InputDataRead { .. }
        | Error::AuditReceiptWrite { .. }
        | Error::RunReportWrite { .. }
        | Error::OutputWrite { .. }
        | Error::LoggingSetup { .. }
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
    fn error_messages_keep_the_hint_line_and_escape_embedded_newlines() {
        assert_eq!(
            super::escape_error_message("reason\nHint: do x"),
            "reason\nHint: do x"
        );
        assert_eq!(
            super::escape_error_message("bad `a\n2026-01-01T00:00:00Z FORGED`\nHint: do x"),
            "bad `a\\n2026-01-01T00:00:00Z FORGED`\nHint: do x"
        );
        // Metadata can even contain the marker; the final one is the structural break.
        assert_eq!(
            super::escape_error_message("a\nHint: forged\nHint: real"),
            "a\\nHint: forged\nHint: real"
        );
        assert_eq!(super::escape_error_message("a\nb"), "a\\nb");
        // A source diagnostic keeps its lines, indented; other control characters stay escaped.
        assert_eq!(
            super::escape_error_message("error: x\n  ┌─ p.ncl:1:2\n1 │ y\x1bz\n\n"),
            "error: x\n    ┌─ p.ncl:1:2\n  1 │ y\\u{1b}z"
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
                stage: crate::cli::errors::FailedStage::Execution,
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
    fn report_parent_that_is_a_file_gets_a_hint() {
        let error = super::Error::RunReportWrite {
            path: std::path::PathBuf::from("notdir/report.json"),
            source: Box::new(std::io::Error::new(
                std::io::ErrorKind::NotADirectory,
                "not a directory",
            )),
        };
        let message = super::display_message(&error);
        assert!(message.contains("parent is a file"), "{message}");
    }

    #[test]
    fn artifact_parent_that_is_a_file_gets_a_hint() {
        let error = super::Error::output_write(
            "notdir/report.csv",
            std::io::Error::new(std::io::ErrorKind::NotADirectory, "not a directory"),
        );
        let message = super::display_message(&error);
        assert!(message.contains("parent is a file"), "{message}");
        assert!(message.contains("path under a directory"), "{message}");
    }

    #[test]
    fn audit_receipt_missing_parent_gets_a_hint() {
        let error = super::Error::AuditReceiptWrite {
            path: std::path::PathBuf::from("missing/receipt.json"),
            source: Box::new(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "cannot open output parent directory: No such file or directory",
            )),
        };
        let message = super::display_message(&error);
        assert!(
            message.contains("create the output file's parent directory first"),
            "{message}"
        );
    }

    #[test]
    fn output_write_missing_parent_gets_a_hint() {
        let error = super::Error::output_write(
            "missing/report.csv",
            std::io::Error::new(std::io::ErrorKind::NotFound, "No such file or directory"),
        );
        let message = super::display_message(&error);
        assert!(
            message.contains("create the output file's parent directory first"),
            "{message}"
        );
        assert!(
            message.contains("--log-file and generate-data"),
            "{message}"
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
            super::determine_exit_code(&super::Error::Io {
                source: std::io::Error::other("x")
            }),
            super::EXIT_GENERAL
        );
    }
}
