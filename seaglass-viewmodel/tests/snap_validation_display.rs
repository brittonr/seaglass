#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use insta::assert_debug_snapshot;
use seaglass_types::pipeline::ValidationErrorRecord;
use seaglass_ui_model::Severity;
use seaglass_validation_core::validation::{ValidationIssue, ValidationResult};
use seaglass_viewmodel::display::validation_display::*;
use std::collections::HashMap;

fn make_result(issues: Vec<ValidationIssue>) -> ValidationResult {
    let errors: Vec<String> = issues
        .iter()
        .filter(|i| matches!(i.severity, Severity::Error | Severity::Critical))
        .map(|i| i.message.clone())
        .collect();
    let warnings: Vec<String> = issues
        .iter()
        .filter(|i| matches!(i.severity, Severity::Warning))
        .map(|i| i.message.clone())
        .collect();
    ValidationResult {
        is_valid: errors.is_empty(),
        errors,
        warnings,
        affected_nodes: vec![],
        issues,
    }
}

fn issue(severity: Severity, msg: &str, cols: Vec<&str>, transforms: Vec<&str>) -> ValidationIssue {
    ValidationIssue {
        severity,
        message: msg.to_string(),
        column: None,
        node_id: None,
        affected_columns: cols.into_iter().map(String::from).collect(),
        affected_transformations: transforms.into_iter().map(String::from).collect(),
    }
}

// ---------- format_validation_summary ----------

#[test]
fn summary_no_issues() {
    let result = make_result(vec![]);
    assert_debug_snapshot!(format_validation_summary(&result));
}

#[test]
fn summary_errors_only() {
    let result = make_result(vec![
        issue(Severity::Error, "Column missing", vec!["name"], vec![]),
        issue(Severity::Critical, "Schema mismatch", vec![], vec![]),
    ]);
    assert_debug_snapshot!(format_validation_summary(&result));
}

#[test]
fn summary_mixed_severities() {
    let result = make_result(vec![
        issue(
            Severity::Error,
            "Null in required field",
            vec!["email"],
            vec![],
        ),
        issue(Severity::Warning, "Truncated value", vec!["name"], vec![]),
        issue(Severity::Warning, "Type coercion", vec!["age"], vec![]),
        issue(Severity::Info, "Row count changed", vec![], vec![]),
    ]);
    assert_debug_snapshot!(format_validation_summary(&result));
}

// ---------- group_issues_by_severity ----------

#[test]
fn group_issues_mixed() {
    let result = make_result(vec![
        issue(Severity::Error, "err1", vec![], vec![]),
        issue(Severity::Warning, "warn1", vec![], vec![]),
        issue(Severity::Info, "info1", vec![], vec![]),
        issue(Severity::Critical, "crit1", vec![], vec![]),
        issue(Severity::Warning, "warn2", vec![], vec![]),
    ]);
    let (errors, warnings, infos) = group_issues_by_severity(&result);
    assert_debug_snapshot!("group_error_count", errors.len());
    assert_debug_snapshot!("group_warning_count", warnings.len());
    assert_debug_snapshot!("group_info_count", infos.len());
    // Errors should include both Error and Critical
    let error_msgs: Vec<_> = errors.iter().map(|(_, i)| &i.message).collect();
    assert_debug_snapshot!("group_error_messages", error_msgs);
}

// ---------- severity helpers ----------

#[test]
fn severity_icons_and_classes() {
    let severities = [
        Severity::Critical,
        Severity::Error,
        Severity::Warning,
        Severity::Info,
    ];
    let icons: Vec<_> = severities.iter().map(|s| get_severity_icon(*s)).collect();
    let classes: Vec<_> = severities.iter().map(|s| get_severity_class(*s)).collect();
    assert_debug_snapshot!("severity_icons", icons);
    assert_debug_snapshot!("severity_classes", classes);
}

// ---------- dialog title ----------

#[test]
fn dialog_title_with_errors() {
    let result = make_result(vec![issue(Severity::Error, "bad", vec![], vec![])]);
    assert_debug_snapshot!(get_dialog_title(&result, "Export"));
}

#[test]
fn dialog_title_warnings_only() {
    let result = make_result(vec![issue(Severity::Warning, "caution", vec![], vec![])]);
    assert_debug_snapshot!(get_dialog_title(&result, "Export"));
}

#[test]
fn dialog_title_clean() {
    let result = make_result(vec![issue(Severity::Info, "note", vec![], vec![])]);
    assert_debug_snapshot!(get_dialog_title(&result, "Export"));
}

// ---------- format_affected_columns ----------

#[test]
fn affected_columns_suite() {
    let cols: Vec<String> = vec!["name", "email", "phone", "address", "city"]
        .into_iter()
        .map(String::from)
        .collect();

    assert_debug_snapshot!("affected_cols_empty", format_affected_columns(&[], 3));
    assert_debug_snapshot!(
        "affected_cols_under_max",
        format_affected_columns(&cols[..2], 3)
    );
    assert_debug_snapshot!("affected_cols_over_max", format_affected_columns(&cols, 3));
}

// ---------- compute_move_up/down_order ----------

#[test]
fn reorder_operations() {
    assert_debug_snapshot!("move_up_middle", compute_move_up_order(5, 2));
    assert_debug_snapshot!("move_up_first", compute_move_up_order(5, 0));
    assert_debug_snapshot!("move_up_out_of_bounds", compute_move_up_order(5, 7));
    assert_debug_snapshot!("move_down_middle", compute_move_down_order(5, 2));
    assert_debug_snapshot!("move_down_last", compute_move_down_order(5, 4));
    assert_debug_snapshot!("move_down_empty", compute_move_down_order(0, 0));
}

// ---------- format_row_error / format_aggregate_error ----------

#[test]
fn format_row_error_snapshot() {
    let error = ValidationErrorRecord::RowLevel {
        node_id: "node1".to_string(),
        node_name: "Input".to_string(),
        column: "email".to_string(),
        row: Some(42),
        original_row: Some(42),
        value: Some("not-an-email".to_string()),
        condition: "regex:.*@.*".to_string(),
        message: "Invalid email format".to_string(),
        color: Some("#ff0000".to_string()),
        tags: vec!["format".to_string()],
    };
    assert_debug_snapshot!(format_row_error(&error));
}

#[test]
fn format_aggregate_error_snapshot() {
    // Use a single key to avoid HashMap iteration order flakiness
    let mut group_by = HashMap::new();
    group_by.insert("department".to_string(), "Sales".to_string());

    let error = ValidationErrorRecord::AggregateLevel {
        node_id: "node2".to_string(),
        node_name: "Validate".to_string(),
        group_by_values: group_by,
        affected_rows: vec![0, 1, 2, 5, 8],
        affected_original_rows: vec![0, 1, 2, 5, 8],
        aggregate_values: HashMap::new(),
        condition: "sum(debit) == sum(credit)".to_string(),
        message: "Debit/credit mismatch".to_string(),
        color: Some("#ff8800".to_string()),
        tags: vec![],
    };
    assert_debug_snapshot!(format_aggregate_error(&error));
}

// ---------- format_error_summary ----------

#[test]
fn error_summary_row_level() {
    let error = ValidationErrorRecord::RowLevel {
        node_id: "n1".to_string(),
        node_name: "Node".to_string(),
        column: "age".to_string(),
        row: Some(10),
        original_row: Some(10),
        value: Some("-5".to_string()),
        condition: "> 0".to_string(),
        message: "Age must be positive".to_string(),
        color: None,
        tags: vec![],
    };
    assert_debug_snapshot!(format_error_summary(&error));
}

// ---------- format_error_summary_compact ----------

#[test]
fn compact_summary_both() {
    assert_eq!(format_error_summary_compact(4, 11), "15 err (4R 11A)");
}

#[test]
fn compact_summary_row_only() {
    assert_eq!(format_error_summary_compact(3, 0), "3 err (3R)");
}

#[test]
fn compact_summary_agg_only() {
    assert_eq!(format_error_summary_compact(0, 7), "7 err (7A)");
}

#[test]
fn compact_summary_zero() {
    assert_eq!(format_error_summary_compact(0, 0), "");
}

#[test]
fn compact_summary_one_each() {
    assert_eq!(format_error_summary_compact(1, 1), "2 err (1R 1A)");
}

// ---------- format_error_summary_full ----------

#[test]
fn full_summary_both() {
    assert_eq!(
        format_error_summary_full(4, 11),
        "15 ERRORS (4 ROW, 11 AGGREGATE)"
    );
}

#[test]
fn full_summary_row_only() {
    assert_eq!(format_error_summary_full(3, 0), "3 ERRORS (3 ROW)");
}

#[test]
fn full_summary_agg_only() {
    assert_eq!(format_error_summary_full(0, 7), "7 ERRORS (7 AGGREGATE)");
}

#[test]
fn full_summary_zero() {
    assert_eq!(format_error_summary_full(0, 0), "");
}
