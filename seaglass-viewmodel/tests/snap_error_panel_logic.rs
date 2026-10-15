#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{Local, TimeZone};
use insta::assert_debug_snapshot;
use seaglass_viewmodel::display::error_panel_logic::*;

fn fixed_now() -> chrono::DateTime<Local> {
    let result = Local.with_ymd_and_hms(2025, 1, 15, 10, 30, 0);
    debug_assert!(matches!(result, chrono::LocalResult::Single(_)));
    match result {
        chrono::LocalResult::Single(dt) => dt,
        _ => {
            debug_assert!(false, "fixed timestamp must resolve to Single");
            Local.from_utc_datetime(
                &chrono::NaiveDate::from_ymd_opt(2000, 1, 1)
                    .and_then(|d| d.and_hms_opt(0, 0, 0))
                    .unwrap_or(chrono::DateTime::<chrono::Utc>::UNIX_EPOCH.naive_utc()),
            )
        }
    }
}

fn make_errors() -> Vec<PipelineError> {
    let now = fixed_now();
    debug_assert!(now.timestamp() > 0, "timestamp must be positive");
    vec![
        PipelineError {
            node_id: "node_1".to_string(),
            node_name: "CSV Import".to_string(),
            node_index: 0,
            error_type: ErrorType::Execution,
            message: "File not found: data/input.csv".to_string(),
            context: Some("Failed while processing 3 transformation(s)".to_string()),
            timestamp: now,
        },
        PipelineError {
            node_id: "node_2".to_string(),
            node_name: "Validate Emails".to_string(),
            node_index: 1,
            error_type: ErrorType::Validation,
            message: "Invalid email format in row 42".to_string(),
            context: Some("Row 43, Column: email, Value: not-an-email".to_string()),
            timestamp: now,
        },
        PipelineError {
            node_id: "node_2".to_string(),
            node_name: "Validate Emails".to_string(),
            node_index: 1,
            error_type: ErrorType::Validation,
            message: "Null value in required column".to_string(),
            context: Some("Row 88, Column: email, Value: N/A".to_string()),
            timestamp: now,
        },
        PipelineError {
            node_id: "node_3".to_string(),
            node_name: "Type Cast".to_string(),
            node_index: 2,
            error_type: ErrorType::TypeConversion,
            message: "Cannot convert 'abc' to integer".to_string(),
            context: Some("Row 5, Column: age, Value: abc".to_string()),
            timestamp: now,
        },
    ]
}

// ---------- group_errors_by_type ----------

#[test]
fn group_errors_mixed_types() {
    let errors = make_errors();
    let groups = group_errors_by_type(&errors);

    let group_titles: Vec<_> = groups.iter().map(|g| g.title).collect();
    let group_icons: Vec<_> = groups.iter().map(|g| g.icon).collect();
    let group_counts: Vec<_> = groups.iter().map(|g| g.errors.len()).collect();

    assert_debug_snapshot!("group_titles", group_titles);
    assert_debug_snapshot!("group_icons", group_icons);
    assert_debug_snapshot!("group_counts", group_counts);
}

#[test]
fn group_errors_empty() {
    let groups = group_errors_by_type(&[]);
    assert_debug_snapshot!(groups.len());
}

#[test]
fn group_errors_single_type() {
    let now = fixed_now();
    let errors = vec![PipelineError {
        node_id: "n1".to_string(),
        node_name: "Node".to_string(),
        node_index: 0,
        error_type: ErrorType::Execution,
        message: "crash".to_string(),
        context: None,
        timestamp: now,
    }];
    let groups = group_errors_by_type(&errors);
    assert_debug_snapshot!("single_type_count", groups.len());
    assert_debug_snapshot!("single_type_title", groups[0].title);
}

// ---------- error_suggestions ----------

#[test]
fn suggestions_by_type() {
    assert_debug_snapshot!(
        "suggestions_execution",
        error_suggestions(&ErrorType::Execution)
    );
    assert_debug_snapshot!(
        "suggestions_validation",
        error_suggestions(&ErrorType::Validation)
    );
    assert_debug_snapshot!(
        "suggestions_type_conversion",
        error_suggestions(&ErrorType::TypeConversion)
    );
}

// ---------- format_error_report_csv ----------

#[test]
fn csv_export_format() {
    let errors = make_errors();
    let csv = format_error_report_csv(&errors);

    // Snapshot the header and structure (first few lines)
    let lines: Vec<_> = csv.lines().collect();
    assert_debug_snapshot!("csv_header", lines[0]);
    assert_debug_snapshot!("csv_line_count", lines.len());

    // Snapshot the full CSV for regression detection
    assert_debug_snapshot!("csv_full", csv);
}
