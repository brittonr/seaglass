// src/bin/cli/output_handling.rs

use seaglass_runtime::executor_compat::{ExecutionDecisionReport, SinkDecision};

pub(crate) mod console;

/// Imperative shell: handles output saving and reporting based on execution mode.
pub fn handle_output_and_reports(
    pipeline: &seaglass_types::pipeline::Pipeline,
    result_table: seaglass_runtime::RuntimeTable,
    matches: &clap::ArgMatches,
    findings: &seaglass_runtime::RuntimeValidationReport,
    validation_report_timestamp: &str,
    decision_report: &ExecutionDecisionReport,
) -> crate::cli::errors::Result<()> {
    debug_assert_ne!(validation_report_timestamp, "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    if let Some(warning) = crate::cli::pipeline::logging::streaming_mode_warning(
        matches.get_flag("enable-streaming"),
        decision_report.plan.streaming_mode.mode,
        &decision_report.plan.streaming_mode.reason,
    ) {
        tracing::warn!("{}", console::escape_control_chars(&warning));
    }
    if matches.get_flag("dry-run") {
        handle_dry_run(
            &result_table,
            matches,
            findings,
            validation_report_timestamp,
            decision_report,
        )
    } else {
        handle_normal(
            &result_table,
            pipeline,
            matches,
            findings,
            validation_report_timestamp,
            decision_report,
        )
    }
}

/// Imperative shell: handles side-effect-free preflight output.
pub fn handle_preflight_report(
    decision_report: &ExecutionDecisionReport,
) -> crate::cli::errors::Result<()> {
    println!("\n=== DRY RUN PREFLIGHT MODE ===");
    println!("Pipeline preflight completed without executing transformations.");
    print_decision_report_summary(decision_report);
    println!("\nNo output file written (dry-run preflight mode)");
    Ok(())
}

/// Imperative shell: handles output display in dry-run mode.
fn handle_dry_run(
    result_table: &seaglass_runtime::RuntimeTable,
    matches: &clap::ArgMatches,
    findings: &seaglass_runtime::RuntimeValidationReport,
    validation_report_timestamp: &str,
    decision_report: &ExecutionDecisionReport,
) -> crate::cli::errors::Result<()> {
    println!("\n=== DRY RUN MODE ===");
    println!("Transformations applied successfully!");
    println!(
        "Final DataFrame shape: {} rows × {} columns",
        result_table.row_count(),
        result_table.column_count()
    );
    print_decision_report_summary(decision_report);

    if matches.get_flag("show-data-preview") {
        print_data_preview(result_table);
    } else {
        print_schema_summary(result_table);
    }
    println!("\nNo output file written (dry-run mode)");

    write_validation_reports(findings, matches, validation_report_timestamp)?;
    Ok(())
}

/// Longest cell rendered in a data preview or sample, in characters.
pub(crate) const PREVIEW_CELL_MAX_CHARS: usize = 120;

/// Shorten one preview cell so a multi-kilobyte value cannot flood the console.
pub(crate) fn truncate_preview_value(value: &str) -> String {
    debug_assert!(PREVIEW_CELL_MAX_CHARS > 0);

    if let Some((byte_index, _)) = value.char_indices().nth(PREVIEW_CELL_MAX_CHARS) {
        let mut truncated = value[..byte_index].to_string();
        truncated.push('…');
        return truncated;
    }
    value.to_string()
}

/// Imperative shell: prints a concise decision-report summary for dry-run users.
fn print_decision_report_summary(report: &ExecutionDecisionReport) {
    if report.nodes.is_empty() {
        return;
    }
    println!("Decision report mode: {:?}", report.mode);
    println!("Planned node decisions: {}", report.nodes.len());
    for node in &report.nodes {
        println!(
            "  {}: {:?} ({:?}) cache={:?}",
            node.node_id, node.action, node.reason, node.cache.status
        );
    }
}

/// Imperative shell: saves output file and writes validation reports.
fn handle_normal(
    result_table: &seaglass_runtime::RuntimeTable,
    pipeline: &seaglass_types::pipeline::Pipeline,
    matches: &clap::ArgMatches,
    findings: &seaglass_runtime::RuntimeValidationReport,
    validation_report_timestamp: &str,
    decision_report: &ExecutionDecisionReport,
) -> crate::cli::errors::Result<()> {
    debug_assert_ne!(validation_report_timestamp, "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    if should_save_output_after_execution(pipeline, decision_report) {
        save_output_file(result_table, pipeline)?;
    }
    write_validation_reports(findings, matches, validation_report_timestamp)?;

    if let seaglass_kernel::pipeline::OutputEndpoint::File(output_file) = &pipeline.io.output {
        println!(
            "Pipeline executed successfully. Output written to: {}",
            console::escape_control_chars(output_file)
        );
    } else {
        println!("Pipeline executed successfully.");
    }
    if matches.get_flag("show-data-preview") {
        // The preview needs executed rows, so it belongs to the completed run;
        // the dry-run planner rejects the flag before reaching this path.
        if decision_report.plan.streaming_mode.mode
            == seaglass_runtime::executor_compat::StreamingModeCode::SourceBounded
        {
            tracing::warn!(
                "--show-data-preview needs executed rows; source-bounded streaming writes rows incrementally, so no preview is printed"
            );
        } else {
            print_data_preview(result_table);
        }
    }
    Ok(())
}

/// Functional core: decide whether the CLI shell still owns output file persistence.
fn should_save_output_after_execution(
    pipeline: &seaglass_types::pipeline::Pipeline,
    decision_report: &ExecutionDecisionReport,
) -> bool {
    matches!(
        pipeline.io.output,
        seaglass_kernel::pipeline::OutputEndpoint::None
    ) && decision_report.plan.sink == SinkDecision::Memory
}

/// Imperative shell: prints schema-only dry-run diagnostics without row values.
fn print_schema_summary(result_table: &seaglass_runtime::RuntimeTable) {
    println!("\nDry-run data preview suppressed. Use --show-data-preview to print rows.");
    println!("Schema:");
    for (name, data_type) in result_table.column_data_types() {
        println!("  {name}: {data_type:?}");
    }
}

/// Imperative shell: prints an explicit, redacted preview of transformed data to stdout.
fn print_data_preview(result_table: &seaglass_runtime::RuntimeTable) {
    const PREVIEW_ROW_LIMIT: u32 = 5;

    println!("\nPreview of transformed data (first 5 rows, sensitive columns redacted):");
    println!(
        "{}",
        format_redacted_data_preview(result_table, PREVIEW_ROW_LIMIT)
    );
}

fn format_redacted_data_preview(
    result_table: &seaglass_runtime::RuntimeTable,
    max_rows: u32,
) -> String {
    let row_count = result_table.row_count().min(max_rows);
    debug_assert!(row_count <= max_rows);
    debug_assert!(row_count <= result_table.row_count());
    let (preview_line_count, row_limit) = match (
        usize::try_from(row_count.saturating_add(1)),
        usize::try_from(row_count),
    ) {
        (Ok(line_count), Ok(row_limit)) => (line_count, row_limit),
        _ => return "preview unavailable: row count exceeds platform range".to_string(),
    };
    // Convert only the previewed rows; the full output stays in backend form.
    let preview = result_table.head(row_limit);
    let result_table = &preview;
    let mut lines = Vec::with_capacity(preview_line_count);
    let column_names = result_table
        .columns()
        .iter()
        .map(|column| console::escape_control_chars(column.name()))
        .collect::<Vec<_>>()
        .join(", ");
    lines.push(format!("columns: {column_names}"));

    for row_index in 0..row_count {
        let Some(storage_index) = usize::try_from(row_index).ok() else {
            lines.push(format!("row {row_index}: <index out of range>"));
            continue;
        };
        let values = result_table
            .columns()
            .iter()
            .map(|column| {
                let value = preview_cell_text(column.name(), column.values().get(storage_index));
                format!("{}={value}", console::escape_control_chars(column.name()))
            })
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("row {row_index}: {values}"));
    }

    lines.join("\n")
}

/// Marker printed instead of a sensitive cell or statistic.
pub(crate) const REDACTED_CELL: &str = seaglass_kernel::redaction::REDACTED_VALUE;

pub(crate) fn is_sensitive_column_name(name: &str) -> bool {
    seaglass_kernel::redaction::is_sensitive_column_name(name)
}

/// Render one preview or sample cell for a console surface.
///
/// Cells of sensitive columns show the redaction marker so credentials and
/// identifiers never reach the console or a log file; every other value is
/// shortened to `PREVIEW_CELL_MAX_CHARS`. A missing cell renders as empty text.
pub(crate) fn preview_cell_text(
    column_name: &str,
    value: Option<&seaglass_runtime::RuntimeValue>,
) -> String {
    if is_sensitive_column_name(column_name) {
        return REDACTED_CELL.to_string();
    }
    let text = value.map_or_else(String::new, seaglass_runtime::RuntimeValue::as_display_text);
    truncate_preview_value(&console::escape_control_chars(&text))
}

/// Imperative shell: saves the result DataFrame to the configured output file.
fn save_output_file(
    result_table: &seaglass_runtime::RuntimeTable,
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> crate::cli::errors::Result<()> {
    let exported =
        seaglass_runtime::save_runtime_table_output(result_table, pipeline).map_err(|error| {
            let output_path = match &pipeline.io.output {
                seaglass_kernel::pipeline::OutputEndpoint::File(path) => path.clone(),
                _ => String::new(),
            };
            crate::cli::errors::Error::output_write(output_path, error)
        })?;
    if let Some(policy) = exported.csv_formula_policy {
        println!("CSV formula policy: {}", policy.as_str());
    }
    Ok(())
}

/// Imperative shell: writes validation reports to files if specified.
/// Always prints a summary to stderr when violations exist.
/// Imperative shell: say so when flags that print results cannot run.
///
/// A failed execution returns before preview or column statistics are built, so
/// an operator who asked for either needs to know they were skipped.
pub fn warn_unexecuted_result_requests(matches: &clap::ArgMatches, reason: &str) {
    debug_assert_ne!(reason, "");

    // `--track-memory` reports from inside the executor, so a validation failure that
    // returns after execution still printed it; only the CLI-built reports are missing.
    for flag in ["show-data-preview", "profile"] {
        if matches.get_flag(flag) {
            tracing::warn!("--{flag} needs executed rows and was skipped: {reason}");
        }
    }
}

/// Imperative shell: say so when requested validation artifacts cannot be written.
///
/// Reports are produced from a completed execution, so a fail/strict-mode
/// violation returns before the writer runs; tell the operator instead of
/// leaving the requested files silently absent.
pub fn warn_unwritten_validation_reports(matches: &clap::ArgMatches, reason: &str) {
    debug_assert_ne!(reason, "");

    for flag in ["validation-report", "validation-csv"] {
        if let Some(path) = matches.get_one::<String>(flag) {
            tracing::warn!("--{flag} '{path}' was not written because {reason}");
        }
    }
}

pub fn write_validation_reports(
    report: &seaglass_runtime::RuntimeValidationReport,
    matches: &clap::ArgMatches,
    validation_report_timestamp: &str,
) -> crate::cli::errors::Result<()> {
    write_kv_validation_report(report, matches, validation_report_timestamp)?;
    write_csv_validation_report(report, matches)?;
    print_validation_summary_to_stderr(report);
    if let Some(notice) = truncation_notice(report) {
        eprintln!("{notice}");
    }
    Ok(())
}

/// Functional core: state when the report files hold only a bounded sample.
///
/// The key-value report carries a `type="truncation"` line; the CSV cannot, so
/// the operator needs the exact totals somewhere visible for both formats.
fn truncation_notice(report: &seaglass_runtime::RuntimeValidationReport) -> Option<String> {
    let omitted = report.omitted_issue_counts();
    if !omitted.has_violations() {
        return None;
    }
    let totals = report.issue_counts();
    Some(format!(
        "Validation details were truncated: reports list {} error(s) and {} warning(s) of {} and {} total",
        totals.errors.saturating_sub(omitted.errors),
        totals.warnings.saturating_sub(omitted.warnings),
        totals.errors,
        totals.warnings
    ))
}

/// Imperative shell: writes key-value validation report to file.
fn write_kv_validation_report(
    report: &seaglass_runtime::RuntimeValidationReport,
    matches: &clap::ArgMatches,
    validation_report_timestamp: &str,
) -> crate::cli::errors::Result<()> {
    debug_assert_ne!(validation_report_timestamp, "");
    if let Some(path) = matches.get_one::<String>("validation-report") {
        debug_assert_ne!(path, "");
        let payload = seaglass_validation_io::report_owner::format_kv_report(
            report,
            validation_report_timestamp,
        );
        seaglass_validation_io::report_owner::publish_report(
            seaglass_validation_io::report_owner::ReportPublicationRequest {
                destination: std::path::Path::new(path),
                payload: &payload,
            },
        )
        .map_err(|error| crate::cli::errors::Error::OutputWrite {
            path: std::path::PathBuf::from(path),
            source: Box::new(error),
        })?;
        println!(
            "Validation report written to: {}",
            console::escape_control_chars(path)
        );
    }
    Ok(())
}

/// Imperative shell: writes CSV validation report to file.
fn write_csv_validation_report(
    report: &seaglass_runtime::RuntimeValidationReport,
    matches: &clap::ArgMatches,
) -> crate::cli::errors::Result<()> {
    debug_assert!(matches.ids().count() <= 64);
    if let Some(path) = matches.get_one::<String>("validation-csv") {
        debug_assert_ne!(path, "");
        let payload =
            seaglass_validation_io::report_owner::format_csv_report(report).map_err(|error| {
                crate::cli::errors::Error::OutputWrite {
                    path: std::path::PathBuf::from(path),
                    source: Box::new(std::io::Error::other(error.to_string())),
                }
            })?;
        seaglass_validation_io::report_owner::publish_report(
            seaglass_validation_io::report_owner::ReportPublicationRequest {
                destination: std::path::Path::new(path),
                payload: &payload,
            },
        )
        .map_err(|error| crate::cli::errors::Error::OutputWrite {
            path: std::path::PathBuf::from(path),
            source: Box::new(error),
        })?;
        println!(
            "Validation CSV written to: {}",
            console::escape_control_chars(path)
        );
        if let Some(policy) = payload.csv_formula_policy() {
            println!("CSV formula policy: {}", policy.as_str());
        }
        print_validation_summary(report);
    }
    Ok(())
}

/// Imperative shell: prints validation error summary to stdout (legacy, for --validation-csv).
fn print_validation_summary(report: &seaglass_runtime::RuntimeValidationReport) {
    debug_assert_ne!(OMITTED_SUMMARY_NODE, "");
    let summary = report.summary_by_node_identity();
    if summary.is_empty() {
        return;
    }
    debug_assert_ne!(summary.len(), 0);
    // Node names are not unique (ids are), so a repeated name names its id as well.
    let mut repeated_names: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut names: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for (name, _, _) in summary
        .keys()
        .filter(|(name, _, _)| name != OMITTED_SUMMARY_NODE)
    {
        if !names.insert(name.as_str()) {
            repeated_names.insert(name.as_str());
        }
    }
    println!("\nValidation Error Summary:");
    for ((node, column, node_id), count) in &summary {
        if node == OMITTED_SUMMARY_NODE {
            // Errors past the collection limit are counted but have no detail record.
            println!("  {count} more errors beyond the recorded details");
            continue;
        }
        let label = if repeated_names.contains(node.as_str()) {
            format!("{node} ({node_id})")
        } else {
            node.clone()
        };
        println!("  Node '{label}', Column '{column}': {count} error(s)");
    }
}

/// Summary key `ValidationReport::summary` uses for errors that have no detail record.
const OMITTED_SUMMARY_NODE: &str = "[omitted validation details]";

/// Imperative shell: prints a formatted validation summary to stderr.
/// Uses the pure viewmodel formatter. Always runs after pipeline execution.
///
/// The runtime returns one merged report, so error records are regrouped by their node id:
/// passing the merged report as a single `Pipeline` entry made a two-node pipeline report
/// "2 violation(s) across 1 node(s)". Node names are not unique, so grouping by name merged
/// two same-named nodes into one block and counted them as one; when the names still repeat,
/// each heading names its node id as well. Warnings carry no node, so they go in an unnamed
/// entry that is counted but gets no heading. When details were truncated the merged report is
/// used unchanged, because only it carries the exact totals.
fn print_validation_summary_to_stderr(report: &seaglass_runtime::RuntimeValidationReport) {
    debug_assert_ne!(OMITTED_SUMMARY_NODE, "");
    // (node id, node name, per-node report); both strings are empty for the warnings entry.
    let mut entries: Vec<(String, String, seaglass_runtime::RuntimeValidationReport)> = Vec::new();
    debug_assert_eq!(entries.len(), 0);
    if report.omitted_issue_counts().has_violations() {
        // Only the merged report carries the exact totals, and it does not retain per-node
        // counts, so the truncated summary names no node rather than claiming "Pipeline" (and
        // one node) for a multi-node pipeline.
        entries.push((String::new(), String::new(), report.clone()));
    } else {
        for error in &report.errors {
            let node_id = error.node_id().to_string();
            let name = error.node_name().to_string();
            match entries
                .iter_mut()
                .find(|(existing, _, _)| *existing == node_id)
            {
                Some((_, _, node_report)) => node_report.errors.push(error.clone()),
                None => {
                    let mut node_report = seaglass_runtime::RuntimeValidationReport::default();
                    node_report.errors.push(error.clone());
                    entries.push((node_id, name, node_report));
                }
            }
        }
        if !report.warnings.is_empty() {
            let mut warnings = seaglass_runtime::RuntimeValidationReport::default();
            warnings.warnings = report.warnings.clone();
            entries.push((String::new(), String::new(), warnings));
        }
    }
    let borrowed: Vec<(String, &seaglass_runtime::RuntimeValidationReport)> = entries
        .iter()
        .map(|(node_id, name, node_report)| {
            let repeated_name = !node_id.is_empty()
                && entries
                    .iter()
                    .filter(|(_, other_name, _)| other_name == name)
                    .count()
                    > 1;
            let label = if repeated_name {
                format!("{name} ({node_id})")
            } else {
                name.clone()
            };
            (label, node_report)
        })
        .collect();
    if let Some(summary) =
        seaglass_display_model::validation_summary::format_validation_summary(&borrowed)
    {
        // Node names and conditions come from the pipeline; a raw newline would forge a
        // summary line. The formatter's own line breaks are structural, so escape each line's
        // content before printing or mirroring it.
        let lines: Vec<String> = summary
            .lines()
            .map(|line| console::escape_control_chars(line).into_owned())
            .collect();
        for line in &lines {
            eprintln!("{line}");
        }
        // `--log-file` promises "including validation failures"; the block goes to stderr
        // directly, so mirror it to the log through a target the console suppresses.
        for line in lines.iter().filter(|line| !line.trim().is_empty()) {
            tracing::info!(target: VALIDATION_SUMMARY_TARGET, "{line}");
        }
    }
}

/// Log target carrying the validation summary to `--log-file` without echoing it on the console.
pub const VALIDATION_SUMMARY_TARGET: &str = "seaglass_cli::validation_summary";

#[cfg(test)]
mod tests {
    use seaglass_runtime::executor_compat::{ExecutionDecisionReport, SinkDecision};
    use seaglass_types::pipeline::Pipeline;

    use super::PREVIEW_CELL_MAX_CHARS;

    const REDACTION_PREVIEW_ROW_LIMIT: u32 = 5;

    #[test]
    fn unwritable_validation_report_fails_the_command() {
        let directory = tempfile::tempdir().expect("create temporary directory");
        let mut report = seaglass_runtime::RuntimeValidationReport::new();
        report.warnings.push("finding".to_string());
        let matches = crate::cli::app::create_cli_app()
            .try_get_matches_from([
                "seaglass-cli",
                "-p",
                "pipeline.json",
                "--validation-report",
                directory.path().to_str().expect("temporary path is UTF-8"),
            ])
            .expect("valid arguments");

        let error = super::write_validation_reports(&report, &matches, "2025-05-20T12:00:00Z")
            .expect_err("writing a report over a directory must fail");

        match error {
            crate::cli::errors::Error::OutputWrite { path, .. } => {
                assert_eq!(path, directory.path());
            }
            other => panic!("expected output write error, got {other:?}"),
        }
    }

    #[test]
    fn truncation_notice_reports_bounded_samples() {
        let mut report = seaglass_runtime::RuntimeValidationReport::new();
        for index in 0..3 {
            report.add_error_record(
                seaglass_types::pipeline::validation_error::ValidationErrorRecord::new_row_level(
                    seaglass_types::pipeline::validation_error::RowLevelErrorParams {
                        node_id: "n1".to_string(),
                        node_name: "P".to_string(),
                        column: "id".to_string(),
                        row: Some(index),
                        original_row: Some(index),
                        value: Some("-1".to_string()),
                        condition: "id > 0".to_string(),
                        message: "must be positive".to_string(),
                        color: None,
                        tags: Vec::new(),
                    },
                ),
            );
        }
        report.warnings.push("sampled".to_string());
        report.warnings.push("sampled".to_string());
        let mut chunk = seaglass_runtime::RuntimeValidationReport::new();
        chunk.warnings.push("sampled".to_string());
        chunk.warnings.push("omitted".to_string());
        report.absorb_bounded(chunk, 3);

        let notice =
            super::truncation_notice(&report).expect("omitted details must produce a notice");

        assert_eq!(
            notice,
            "Validation details were truncated: reports list 3 error(s) and 3 warning(s) of 3 and 4 total"
        );
    }

    #[test]
    fn truncation_notice_is_absent_without_omission() {
        let mut report = seaglass_runtime::RuntimeValidationReport::new();
        report.warnings.push("only warning".to_string());

        assert_eq!(super::truncation_notice(&report), None);
    }

    #[test]
    fn sensitive_columns_cover_common_credentials_and_identifiers() {
        for name in [
            "password",
            "user_passwd",
            "apiKey",
            "private_key_pem",
            "authorization",
            "session_cookie",
            "ssn",
            "customer_ssn",
            "social_security_number",
            "credit_card",
            "card_number",
            "cvv",
            "cvc_code",
            "refresh_token",
            "pin_code",
            "passport_number",
            "iban",
            "account_number",
            "routing_number",
            "national_id",
            "bank_account",
            "pin",
            "otp",
            "dob",
        ] {
            assert!(
                super::is_sensitive_column_name(name),
                "{name} should redact"
            );
        }

        for name in [
            "name",
            "score",
            "key_id",
            "cardinality",
            "age",
            "mapping",
            "shipping",
        ] {
            assert!(
                !super::is_sensitive_column_name(name),
                "{name} should not redact"
            );
        }
    }

    #[test]
    fn preview_values_are_bounded_and_marked_when_truncated() {
        assert_eq!(super::truncate_preview_value("ada"), "ada");

        let exact = "x".repeat(super::PREVIEW_CELL_MAX_CHARS);
        assert_eq!(super::truncate_preview_value(&exact), exact);

        let long = "x".repeat(super::PREVIEW_CELL_MAX_CHARS + 1);
        let truncated = super::truncate_preview_value(&long);
        assert_eq!(truncated.chars().count(), super::PREVIEW_CELL_MAX_CHARS + 1);
        assert!(truncated.ends_with('…'));

        let wide = "東".repeat(super::PREVIEW_CELL_MAX_CHARS + 5);
        let truncated_wide = super::truncate_preview_value(&wide);
        assert_eq!(
            truncated_wide.chars().count(),
            super::PREVIEW_CELL_MAX_CHARS + 1
        );
    }

    #[test]
    fn sensitive_column_detector_matches_common_secret_names() {
        for name in ["password", "api_token", "clientSecret", "api_key", "apikey"] {
            assert!(
                super::is_sensitive_column_name(name),
                "{name} should be sensitive"
            );
        }
        assert!(!super::is_sensitive_column_name("customer_name"));
    }

    #[test]
    fn preview_values_cut_at_the_limit_by_character_not_byte() {
        // `docs/debug_mode.md`: a preview cell longer than 120 characters is cut and ends with
        // `…`. The cut must fall on a character boundary, or a multibyte cell would panic.
        let exact = "x".repeat(PREVIEW_CELL_MAX_CHARS);
        assert_eq!(super::truncate_preview_value(&exact), exact);

        let over = format!("{}y", "x".repeat(PREVIEW_CELL_MAX_CHARS));
        let cut = super::truncate_preview_value(&over);
        assert_eq!(cut.chars().count(), PREVIEW_CELL_MAX_CHARS + 1);
        assert!(cut.ends_with('…'), "{cut:?}");
        assert!(cut.starts_with(&exact), "{cut:?}");

        let multibyte = "é".repeat(PREVIEW_CELL_MAX_CHARS + 5);
        let cut = super::truncate_preview_value(&multibyte);
        assert_eq!(cut.chars().count(), PREVIEW_CELL_MAX_CHARS + 1);
        assert_eq!(
            cut[..cut.len() - '…'.len_utf8()],
            "é".repeat(PREVIEW_CELL_MAX_CHARS)
        );
    }

    #[test]
    fn redacted_preview_hides_sensitive_values_but_keeps_safe_values() {
        let table = seaglass_runtime::RuntimeTable::new(vec![
            seaglass_runtime::RuntimeColumn::text("customer", ["alice"])
                .expect("customer column should build"),
            seaglass_runtime::RuntimeColumn::text("password", ["super-secret-password"])
                .expect("password column should build"),
            seaglass_runtime::RuntimeColumn::text("api_token", ["token-123"])
                .expect("token column should build"),
        ])
        .expect("test table should build");

        let preview = super::format_redacted_data_preview(&table, REDACTION_PREVIEW_ROW_LIMIT);

        assert!(preview.contains("customer="));
        assert!(preview.contains("alice"));
        assert!(preview.contains("password=[REDACTED]"));
        assert!(preview.contains("api_token=[REDACTED]"));
        assert!(!preview.contains("super-secret-password"));
        assert!(!preview.contains("token-123"));
    }

    #[test]
    fn preview_cell_text_redacts_sensitive_columns_and_keeps_the_rest() {
        let table = seaglass_runtime::RuntimeTable::new(vec![
            seaglass_runtime::RuntimeColumn::text("customer", ["alice"])
                .expect("customer column should build"),
            seaglass_runtime::RuntimeColumn::text("password", ["super-secret-password"])
                .expect("password column should build"),
        ])
        .expect("test table should build");

        let cells = table
            .columns()
            .iter()
            .map(|column| super::preview_cell_text(column.name(), column.values().first()))
            .collect::<Vec<_>>();

        assert_eq!(cells, ["alice", "[REDACTED]"]);
        assert_eq!(super::preview_cell_text("customer", None), "");
        assert_eq!(super::preview_cell_text("password", None), "[REDACTED]");
    }

    #[test]
    fn preview_keeps_one_line_per_row_when_data_contains_control_characters() {
        let table =
            seaglass_runtime::RuntimeTable::new(vec![seaglass_runtime::RuntimeColumn::text(
                "na\nme",
                ["x\u{1b}[2J\nFORGED"],
            )
            .expect("hostile column should build")])
            .expect("test table should build");

        let preview = super::format_redacted_data_preview(&table, REDACTION_PREVIEW_ROW_LIMIT);

        assert_eq!(
            preview.lines().count(),
            2,
            "columns line plus one row: {preview:?}"
        );
        assert!(!preview.contains('\u{1b}'), "{preview:?}");
        assert!(
            preview.contains("na\\nme=x\\u{1b}[2J\\nFORGED"),
            "{preview:?}"
        );
    }

    #[test]
    fn memory_sink_without_configured_output_keeps_cli_output_save_enabled() {
        let pipeline = Pipeline::new();
        let mut report = ExecutionDecisionReport::default();
        report.plan.sink = SinkDecision::Memory;

        assert!(super::should_save_output_after_execution(
            &pipeline, &report
        ));
    }

    #[test]
    fn configured_output_skips_cli_output_save_after_executor_publication() {
        let mut pipeline = Pipeline::new();
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File("out.csv".to_string());
        let mut report = ExecutionDecisionReport::default();
        report.plan.sink = SinkDecision::Memory;

        assert!(!super::should_save_output_after_execution(
            &pipeline, &report
        ));
    }

    #[test]
    fn streaming_file_sink_skips_cli_output_save() {
        let pipeline = Pipeline::new();
        let mut report = ExecutionDecisionReport::default();
        report.plan.sink = SinkDecision::StreamingFile;

        assert!(!super::should_save_output_after_execution(
            &pipeline, &report
        ));
    }

    #[test]
    fn redacted_preview_respects_row_limit() {
        const PREVIEW_ROW_LIMIT: u32 = 2;

        let table =
            seaglass_runtime::RuntimeTable::new(vec![seaglass_runtime::RuntimeColumn::text(
                "value",
                ["one", "two", "three"],
            )
            .expect("value column should build")])
            .expect("test table should build");

        let preview = super::format_redacted_data_preview(&table, PREVIEW_ROW_LIMIT);

        assert!(preview.contains("row 0"));
        assert!(preview.contains("row 1"));
        assert!(!preview.contains("row 2"));
        assert!(!preview.contains("three"));
    }
}
