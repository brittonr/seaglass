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
    debug_assert_ne!(cases.len(), 0);
    for err in &cases {
        assert!(err.is_recoverable(), "expected recoverable: {err}");
    }
}

#[test]
fn execution_failure_memory_budget_is_recoverable() {
    let err = Error::ExecutionFailure {
        stage: FailedStage::Execution,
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
            stage: FailedStage::Execution,
            reason: "fail".into(),
        },
        Error::LoggingSetup {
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
    debug_assert_ne!(cases.len(), 0);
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
    assert_eq!(
        Error::OutputExists {
            path: std::path::PathBuf::from("x")
        }
        .category(),
        "output"
    );
    assert_eq!(
        Error::InvalidRuntimeOptions {
            reason: "bad".to_string()
        }
        .category(),
        "runtime"
    );
}

#[test]
fn category_execution() {
    assert_eq!(
        Error::ExecutionFailure {
            stage: FailedStage::Execution,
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
        Error::PipelineValidation {
            details: "x".into(),
        },
    ];
    debug_assert_ne!(cases.len(), 0);
    for err in &cases {
        assert_ne!(
            err.suggestions().len(),
            0,
            "expected suggestions for: {err}"
        );
    }
}

#[test]
fn suggestions_fallback_for_non_recoverable() {
    let err = Error::ExecutionFailure {
        stage: FailedStage::Execution,
        reason: "r".into(),
    };
    let suggestions = err.suggestions();
    assert_ne!(suggestions.len(), 0, "fallback suggestions should exist");
}

#[test]
fn output_row_limit_failure_names_the_flag_that_raises_it() {
    let reason = "Output row limit exceeded: output has 1200000 rows, limit 1000000 rows";

    let operator_reason = Error::operator_failure_reason(reason.to_string());

    assert!(operator_reason.starts_with(reason), "{operator_reason}");
    assert!(
        operator_reason.contains("--max-output-rows <ROWS>"),
        "{operator_reason}"
    );
}

#[test]
fn read_limit_failure_names_the_format_that_loads_without_it() {
    let reason = "Whole-file read limit exceeded for 'big.ndjson': 92606400 bytes > 67108864 bytes";

    let operator_reason = Error::operator_failure_reason(reason.to_string());

    assert!(operator_reason.starts_with(reason), "{operator_reason}");
    assert!(
        operator_reason.contains("convert a large input to CSV"),
        "{operator_reason}"
    );
}

#[test]
fn text_column_failures_say_which_conversion_comes_first() {
    // Messages the engine gave for FormatDate, AddDays, a sum, and Abs on columns the CSV
    // reader loaded as text. The component extractors name their own conversion, so they no
    // longer reach this hint.
    for reason in [
        "Transformation failed: Failed to collect lazy frame: `to_string` operation not supported for dtype `str`",
        "Transformation failed: Failed to collect lazy frame: + not allowed on str and duration[ms]",
        "Transformation failed: Failed to collect lazy frame: `sum` operation not supported for dtype `str`",
        "Transformation failed: Failed to collect lazy frame: arithmetic on dtypes str and dyn int is not allowed",
    ] {
        let operator_reason = Error::operator_failure_reason(reason.to_string());
        assert!(operator_reason.starts_with(reason), "{operator_reason}");
        assert!(
            operator_reason.contains("Hint: the column holds text; convert it first with ParseDate"),
            "{operator_reason}"
        );
    }
}

#[test]
fn withheld_diagnostics_mention_input_paths_and_the_working_directory() {
    let hint = Error::operator_failure_reason(
        seaglass_runtime::executor_compat::REDACTED_DIAGNOSTIC.to_string(),
    );
    assert!(hint.contains("input and output paths"), "{hint}");
    assert!(hint.contains("inside the working directory"), "{hint}");
}

#[test]
fn output_path_policy_failures_name_the_fix() {
    let directory = Error::operator_failure_reason(
        "Pipeline execution failed: Output path rejected by policy: output path is a directory"
            .to_string(),
    );
    assert!(
        directory.contains("not an existing directory"),
        "{directory}"
    );

    for reason in [
        "Output path rejected by policy: output path traversal is not allowed",
        "Output path rejected by policy: output path escapes the allowed output root",
    ] {
        let hint = Error::operator_failure_reason(reason.to_string());
        assert!(hint.contains("inside the working directory"), "{hint}");
    }
}

#[test]
fn not_a_directory_points_at_the_parent_file() {
    let reason = "Transformation failed: CSV write failed: IO error: Not a directory (os error 20)";
    let hint = Error::operator_failure_reason(reason.to_string());
    assert!(hint.contains("parent is a file"), "{hint}");
    assert!(hint.contains("under a directory"), "{hint}");
}

#[test]
fn missing_output_parent_points_at_the_publication_matrix() {
    let reason = "Pipeline execution failed: Output path rejected by policy: output parent \
                  is unavailable inside policy root: No such file or directory (os error 2)";
    let hint = Error::operator_failure_reason(reason.to_string());
    assert!(
        hint.contains("create the output file's parent directory first"),
        "{hint}"
    );
    assert!(
        hint.contains("only --log-file and generate-data create missing parents"),
        "{hint}"
    );
}

#[test]
fn the_stage_prefix_is_not_repeated() {
    // `ExecutorError::PipelineExecution` renders as `Pipeline execution failed: ...` and
    // `Error::ExecutionFailure` adds `<stage> failed: ` again, so the CLI printed the stage
    // twice for a Join node that also carried another transformation.
    let reason = "Pipeline execution failed: Node 'left' has a Join transformation mixed with \
                  1 other transform(s). Join must be the only transformation on a node.";
    let operator_reason = Error::operator_failure_reason(reason.to_string());
    assert_eq!(
        operator_reason,
        "Node 'left' has a Join transformation mixed with 1 other transform(s). Join must be \
         the only transformation on a node."
    );
    // Any other message is left alone.
    let other = "Failed to read CSV: boom";
    assert_eq!(Error::operator_failure_reason(other.to_string()), other);
}

#[test]
fn mixed_type_comparisons_name_both_possible_text_sides() {
    // `amount > '6'` on a float column gives the same message as `txt > 6` on a text column,
    // so the hint used to say "the column holds text" for a numeric column.
    let text_and_number = "Transformation failed: Failed to collect lazy frame: cannot compare \
                           string with numeric type (f64)";
    let date_and_text = "Transformation failed: Failed to collect lazy frame: cannot compare \
                         'date/datetime/time' to a string value";

    let number_hint = Error::operator_failure_reason(text_and_number.to_string());
    let date_hint = Error::operator_failure_reason(date_and_text.to_string());

    assert!(
        number_hint.ends_with(
            "Hint: one side of the comparison is text: write a number without quotes \
             (`amount > 6`, not `amount > '6'`), or convert a text column first with ToInt or \
             ToFloat"
        ),
        "{number_hint}"
    );
    assert!(
        date_hint.ends_with(
            "Hint: a quoted value is text, not a date: write `DATE '2024-01-15'` or \
             `TIMESTAMP '2024-01-15 10:00:00'` in the condition"
        ),
        "{date_hint}"
    );
}

#[test]
fn unparseable_date_text_gets_an_explicit_format_hint() {
    let reason = "Validation execution error: Validation failed: could not find an \
                  appropriate format to parse dates, please define a format";
    let hint = Error::operator_failure_reason(reason.to_string());
    assert!(hint.contains("YYYY-MM-DD"), "{hint}");
    assert!(hint.contains("ParseDate/ToDate"), "{hint}");
}

#[test]
fn time_zone_offsets_get_a_parse_hint() {
    let reason = "Validation execution error: Validation failed: `strptime` / \
                  `to_datetime` was called with no format and no time zone, but a time zone \
                  is part of the input";
    let hint = Error::operator_failure_reason(reason.to_string());
    assert!(hint.contains("time-zone offset"), "{hint}");
    assert!(hint.contains("explicit format"), "{hint}");
}

#[test]
fn invalid_calendar_literals_get_a_date_hint_not_polars_strict_advice() {
    let reason = "Validation execution error: Validation failed: conversion from `str` to \
                  `date` failed in column 'literal' for 1 out of 1 values: [\"2024-13-01\"]";
    let hint = Error::operator_failure_reason(reason.to_string());
    assert!(hint.contains("not a real calendar value"), "{hint}");
    assert!(hint.contains("month 01-12"), "{hint}");
}

#[test]
fn validation_missing_columns_explain_the_pre_transformation_input() {
    let reason = "Validation failed: Node 'n' validation 'r' reported 1 fail-mode violation(s); \
                  first violation: Validation execution error: Validation failed: not found: \
                  unable to find column \"x\"; valid columns: [\"a\"]";
    let hint = Error::operator_failure_reason(reason.to_string());
    assert!(
        hint.contains("a validation rule sees the node's input before its transformations"),
        "{hint}"
    );
    assert!(hint.contains("on the next node"), "{hint}");
}

#[test]
fn validation_date_failures_explain_the_pre_transformation_input() {
    let reason = "Validation failed: Node 'n' validation 'r' reported 1 warning(s); first \
                  violation: Validation execution error: Validation failed: cannot compare \
                  'date/datetime/time' to a string value";
    let hint = Error::operator_failure_reason(reason.to_string());
    assert!(
        hint.contains("Validation rules run before the node's transformations"),
        "{hint}"
    );
    assert!(
        hint.contains("parse the column in an earlier node"),
        "{hint}"
    );
}

#[test]
fn numeric_column_failures_name_to_string() {
    let reason = "Transformation failed: Failed to collect lazy frame: invalid series dtype: \
                  expected `String`, got `i64` for series with name `id`";

    let operator_reason = Error::operator_failure_reason(reason.to_string());

    assert!(operator_reason.starts_with(reason), "{operator_reason}");
    assert!(
        operator_reason.ends_with("Hint: the column is not text; convert it first with ToString"),
        "{operator_reason}"
    );
}

#[test]
fn date_column_failures_point_at_format_date() {
    for dtype in ["date", "datetime"] {
        let reason = format!(
            "Transformation failed: Failed to collect lazy frame: invalid series dtype: \
             expected `String`, got `{dtype}` for series with name `day`"
        );
        let operator_reason = Error::operator_failure_reason(reason);
        assert!(
            operator_reason.contains("already holds a date or datetime, not text"),
            "{operator_reason}"
        );
        assert!(operator_reason.contains("FormatDate"), "{operator_reason}");
    }
}

#[test]
fn streaming_refusals_say_to_run_in_memory() {
    for reason in [
        "Unsupported feature: Transformation 'Sort' is not compatible with streaming mode",
        "Unsupported feature: Validation 'six' on node 'n1' calls an aggregate function (SUM, \
         COUNT, AVG, MIN, MAX, ...), which needs the whole table, but streaming evaluates rules \
         one chunk at a time",
        "Unsupported feature: streaming execution does not yet preserve join_source semantics",
        "Unsupported feature: provider endpoints require bounded in-memory execution",
        "Unsupported format: Excel files don't support streaming. Convert to CSV or Parquet first.",
    ] {
        let operator_reason = Error::operator_failure_reason(reason.to_string());
        assert!(operator_reason.starts_with(reason), "{operator_reason}");
        assert!(
            operator_reason.ends_with(
                "Hint: run without --enable-streaming to process the whole input in memory"
            ),
            "{operator_reason}"
        );
    }
    let unrelated = "Unsupported feature: schema TransformPlan lowering does not support 'Foo'";
    assert_eq!(
        Error::operator_failure_reason(unrelated.to_string()),
        unrelated
    );
}

#[test]
fn other_execution_failures_keep_their_reason_unchanged() {
    let reason = "Memory budget exceeded: requested 2 bytes, limit 1 bytes";

    assert_eq!(Error::operator_failure_reason(reason.to_string()), reason);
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
fn constructor_read_failure_distinguishes_missing_files() {
    let missing = Error::read_failure(
        "catalog.json",
        std::io::Error::from(std::io::ErrorKind::NotFound),
    );
    assert!(matches!(missing, Error::InputFileNotFound { .. }));

    let unreadable = Error::read_failure(
        "catalog.json",
        std::io::Error::from(std::io::ErrorKind::PermissionDenied),
    );
    assert!(matches!(unreadable, Error::InputDataRead { .. }));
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
fn execution_failures_name_the_stage_not_a_node() {
    // Every caller passed a backend or stage name as `node_id`, so failures read
    // `Pipeline execution failed at node 'polars'` although no node is called that.
    let execution = Error::ExecutionFailure {
        stage: FailedStage::Execution,
        reason: "Transformation failed: OOM".into(),
    };
    let registry = Error::ExecutionFailure {
        stage: FailedStage::Registry,
        reason: "duplicate name".into(),
    };

    assert_eq!(
        execution.to_string(),
        "Pipeline execution failed: Transformation failed: OOM"
    );
    assert_eq!(
        registry.to_string(),
        "Transformation registry setup failed: duplicate name"
    );
}
