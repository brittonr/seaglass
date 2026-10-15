use super::*;

fn make_io_error() -> Box<dyn std::error::Error + Send + Sync> {
    Box::new(std::io::Error::new(std::io::ErrorKind::NotFound, "test"))
}

// --- is_recoverable ---

#[test]
fn recoverable_cases() {
    let cases: Vec<Error> = vec![
        Error::PipelineConfig {
            reason: "bad".into(),
        },
        Error::PipelineValidation {
            details: "bad".into(),
        },
        Error::InputFileNotFound {
            path: std::path::PathBuf::from("x"),
        },
        Error::UnsupportedInputFormat {
            path: std::path::PathBuf::from("x"),
        },
        Error::InvalidArguments {
            message: "bad".into(),
        },
        Error::MemoryBudgetExceeded {
            requested_mb: 2048,
            limit_mb: 1024,
        },
    ];
    debug_assert!(!cases.is_empty());
    for err in &cases {
        assert!(err.is_recoverable(), "expected recoverable: {err}");
    }
}

#[test]
fn execution_failure_memory_budget_is_recoverable() {
    let err = Error::ExecutionFailure {
        node_id: "polars".into(),
        reason: "executor failed: Memory budget exceeded: requested 311 bytes, limit 0 bytes"
            .into(),
    };

    assert!(err.is_recoverable());
    assert!(err
        .suggestions()
        .contains(&"Increase the memory budget with --memory-budget-mb"));
}

#[test]
fn non_recoverable_cases() {
    let cases: Vec<Error> = vec![
        Error::InputDataRead {
            path: std::path::PathBuf::from("x"),
            source: make_io_error(),
        },
        Error::OutputWrite {
            path: std::path::PathBuf::from("x"),
            source: make_io_error(),
        },
        Error::ExecutionFailure {
            node_id: "n1".into(),
            reason: "fail".into(),
        },
        Error::LoggingSetup {
            path: std::path::PathBuf::from("x"),
            source: make_io_error(),
        },
        Error::CacheOperation {
            operation: "read".into(),
            path: std::path::PathBuf::from("x"),
            source: make_io_error(),
        },
        Error::ValidationReportFailed {
            reason: "fail".into(),
        },
        Error::TypeInferenceFailed {
            column: "c".into(),
            reason: "fail".into(),
        },
        Error::StreamingNotSupported {
            reason: "sort".into(),
        },
    ];
    debug_assert!(!cases.is_empty());
    for err in &cases {
        assert!(!err.is_recoverable(), "expected non-recoverable: {err}");
    }
}

// --- category ---

#[test]
fn category_pipeline() {
    assert_eq!(
        Error::PipelineConfig { reason: "x".into() }.category(),
        "pipeline"
    );
    assert_eq!(
        Error::PipelineValidation {
            details: "x".into()
        }
        .category(),
        "pipeline"
    );
}

#[test]
fn category_input() {
    assert_eq!(
        Error::InputFileNotFound {
            path: std::path::PathBuf::from("x")
        }
        .category(),
        "input"
    );
    assert_eq!(
        Error::UnsupportedInputFormat {
            path: std::path::PathBuf::from("x")
        }
        .category(),
        "input"
    );
}

#[test]
fn category_execution() {
    assert_eq!(
        Error::ExecutionFailure {
            node_id: "n".into(),
            reason: "r".into()
        }
        .category(),
        "execution"
    );
}

#[test]
fn category_memory() {
    assert_eq!(
        Error::MemoryBudgetExceeded {
            requested_mb: 2,
            limit_mb: 1
        }
        .category(),
        "memory"
    );
}

#[test]
fn category_output() {
    assert_eq!(
        Error::OutputWrite {
            path: std::path::PathBuf::from("x"),
            source: make_io_error()
        }
        .category(),
        "output"
    );
}

// --- suggestions ---

#[test]
fn suggestions_nonempty_for_recoverable() {
    let cases: Vec<Error> = vec![
        Error::PipelineConfig { reason: "x".into() },
        Error::InputFileNotFound {
            path: std::path::PathBuf::from("x"),
        },
        Error::UnsupportedInputFormat {
            path: std::path::PathBuf::from("x"),
        },
        Error::MemoryBudgetExceeded {
            requested_mb: 2,
            limit_mb: 1,
        },
        Error::InvalidArguments {
            message: "x".into(),
        },
    ];
    debug_assert!(!cases.is_empty());
    for err in &cases {
        assert!(
            !err.suggestions().is_empty(),
            "expected suggestions for: {err}"
        );
    }
}

#[test]
fn suggestions_fallback_for_non_recoverable() {
    let err = Error::ExecutionFailure {
        node_id: "n".into(),
        reason: "r".into(),
    };
    let suggestions = err.suggestions();
    assert!(!suggestions.is_empty(), "fallback suggestions should exist");
}

// --- constructors ---

#[test]
fn constructor_input_data_read() {
    let err = Error::input_data_read(
        "data.csv",
        std::io::Error::new(std::io::ErrorKind::NotFound, "gone"),
    );
    assert!(matches!(err, Error::InputDataRead { .. }));
    assert_eq!(err.category(), "input");
}

#[test]
fn constructor_output_write() {
    let err = Error::output_write(
        "out.csv",
        std::io::Error::new(std::io::ErrorKind::PermissionDenied, "no"),
    );
    assert!(matches!(err, Error::OutputWrite { .. }));
    assert_eq!(err.category(), "output");
}

#[test]
fn constructor_logging_setup() {
    let err = Error::logging_setup(
        "/var/log/x.log",
        std::io::Error::new(std::io::ErrorKind::PermissionDenied, "no"),
    );
    assert!(matches!(err, Error::LoggingSetup { .. }));
    assert_eq!(err.category(), "logging");
}

// --- Display ---

#[test]
fn display_includes_context() {
    let err = Error::InputFileNotFound {
        path: std::path::PathBuf::from("/tmp/missing.csv"),
    };
    let msg = format!("{err}");
    assert!(
        msg.contains("/tmp/missing.csv"),
        "display should include path: {msg}"
    );
}

#[test]
fn display_execution_failure_includes_node() {
    let err = Error::ExecutionFailure {
        node_id: "node_42".into(),
        reason: "OOM".into(),
    };
    let msg = format!("{err}");
    assert!(
        msg.contains("node_42"),
        "display should include node_id: {msg}"
    );
    assert!(msg.contains("OOM"), "display should include reason: {msg}");
}
