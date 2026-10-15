// src/bin/cli/output_handling.rs

use seaglass_runtime::executor_compat::{ExecutionDecisionReport, SinkDecision};

/// Imperative shell: handles output saving and reporting based on execution mode.
pub fn handle_output_and_reports(
    pipeline: &seaglass_types::pipeline::Pipeline,
    result_table: seaglass_runtime::RuntimeTable,
    matches: &clap::ArgMatches,
    findings: &seaglass_runtime::RuntimeValidationReport,
    validation_report_timestamp: &str,
    decision_report: &ExecutionDecisionReport,
) -> crate::cli::errors::Result<()> {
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
    if should_save_output_after_execution(pipeline, decision_report) {
        save_output_file(result_table, pipeline)?;
    }
    write_validation_reports(findings, matches, validation_report_timestamp)?;

    if let Some(output_file) = pipeline.io.output_file.as_ref() {
        println!("Pipeline executed successfully. Output written to: {output_file}");
    } else {
        println!("Pipeline executed successfully.");
    }
    Ok(())
}

/// Functional core: decide whether the CLI shell still owns output file persistence.
fn should_save_output_after_execution(
    pipeline: &seaglass_types::pipeline::Pipeline,
    decision_report: &ExecutionDecisionReport,
) -> bool {
    pipeline.io.output_file.is_none() && decision_report.plan.sink == SinkDecision::Memory
}

/// Imperative shell: prints schema-only dry-run diagnostics without row values.
fn print_schema_summary(result_table: &seaglass_runtime::RuntimeTable) {
    println!("\nDry-run data preview suppressed. Use --show-data-preview to print rows.");
    println!("Schema:");
    for column in result_table.columns() {
        println!("  {}: {:?}", column.name(), column.data_type());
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
    let preview_line_count = match usize::try_from(row_count.saturating_add(1)) {
        Ok(line_count) => line_count,
        Err(_) => return "preview unavailable: row count exceeds platform range".to_string(),
    };
    let mut lines = Vec::with_capacity(preview_line_count);
    let column_names = result_table
        .columns()
        .iter()
        .map(seaglass_runtime::RuntimeColumn::name)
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
                let value = if is_sensitive_column_name(column.name()) {
                    "[REDACTED]".to_string()
                } else {
                    column
                        .values()
                        .get(storage_index)
                        .map_or_else(String::new, seaglass_runtime::RuntimeValue::as_display_text)
                };
                format!("{}={value}", column.name())
            })
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("row {row_index}: {values}"));
    }

    lines.join("\n")
}

fn is_sensitive_column_name(name: &str) -> bool {
    let normalized = name.to_ascii_lowercase();
    ["password", "token", "secret", "api_key", "apikey"]
        .iter()
        .any(|marker| normalized.contains(marker))
}

/// Imperative shell: saves the result DataFrame to the configured output file.
fn save_output_file(
    result_table: &seaglass_runtime::RuntimeTable,
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> crate::cli::errors::Result<()> {
    seaglass_runtime::save_runtime_table_output(result_table, pipeline).map_err(|error| {
        let output_path = match &pipeline.io.output_file {
            Some(path) => path.clone(),
            None => String::new(),
        };
        crate::cli::errors::Error::output_write(output_path, error)
    })
}

/// Imperative shell: writes validation reports to files if specified.
/// Always prints a summary to stderr when violations exist.
pub fn write_validation_reports(
    report: &seaglass_runtime::RuntimeValidationReport,
    matches: &clap::ArgMatches,
    validation_report_timestamp: &str,
) -> crate::cli::errors::Result<()> {
    write_kv_validation_report(report, matches, validation_report_timestamp)?;
    write_csv_validation_report(report, matches)?;
    print_validation_summary_to_stderr(report);
    Ok(())
}

/// Imperative shell: writes key-value validation report to file.
fn write_kv_validation_report(
    report: &seaglass_runtime::RuntimeValidationReport,
    matches: &clap::ArgMatches,
    validation_report_timestamp: &str,
) -> crate::cli::errors::Result<()> {
    if let Some(path) = matches.get_one::<String>("validation-report") {
        let payload = seaglass_validation_io::report_owner::format_kv_report(
            report,
            validation_report_timestamp,
        );
        let result = seaglass_validation_io::report_owner::publish_report(
            seaglass_validation_io::report_owner::ReportPublicationRequest {
                destination: std::path::Path::new(path),
                payload: &payload,
            },
        );
        if let Err(error) = result {
            tracing::warn!("Failed to write validation report to file: {}", error);
        } else {
            println!("Validation report written to: {path}");
        }
    }
    Ok(())
}

/// Imperative shell: writes CSV validation report to file.
fn write_csv_validation_report(
    report: &seaglass_runtime::RuntimeValidationReport,
    matches: &clap::ArgMatches,
) -> crate::cli::errors::Result<()> {
    if let Some(path) = matches.get_one::<String>("validation-csv") {
        let result = match seaglass_validation_io::report_owner::format_csv_report(report) {
            Ok(payload) => seaglass_validation_io::report_owner::publish_report(
                seaglass_validation_io::report_owner::ReportPublicationRequest {
                    destination: std::path::Path::new(path),
                    payload: &payload,
                },
            )
            .map_err(|error| error.to_string()),
            Err(error) => Err(error.to_string()),
        };
        if let Err(error) = result {
            tracing::warn!("Failed to write validation CSV: {}", error);
        } else {
            println!("Validation CSV written to: {path}");
            print_validation_summary(report);
        }
    }
    Ok(())
}

/// Imperative shell: prints validation error summary to stdout (legacy, for --validation-csv).
fn print_validation_summary(report: &seaglass_runtime::RuntimeValidationReport) {
    let summary = report.summary();
    if !summary.is_empty() {
        println!("\nValidation Error Summary:");
        for ((node, column), count) in summary.iter() {
            println!("  Node '{node}', Column '{column}': {count} errors");
        }
    }
}

/// Imperative shell: prints a formatted validation summary to stderr.
/// Uses the pure viewmodel formatter. Always runs after pipeline execution.
fn print_validation_summary_to_stderr(report: &seaglass_runtime::RuntimeValidationReport) {
    let entries = [("Pipeline".to_string(), report)];
    if let Some(summary) =
        seaglass_display_model::validation_summary::format_validation_summary(&entries)
    {
        eprint!("{summary}");
    }
}

#[cfg(test)]
mod tests {
    use seaglass_runtime::executor_compat::{ExecutionDecisionReport, SinkDecision};
    use seaglass_types::pipeline::Pipeline;

    const REDACTION_PREVIEW_ROW_LIMIT: u32 = 5;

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
        pipeline.io.output_file = Some("out.csv".to_string());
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
