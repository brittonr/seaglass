//! Semantic table diff CLI command (`seaglass-cli diff`).

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

/// Parsed options for `seaglass-cli diff`.
#[derive(Debug, Clone)]
pub struct Options {
    pub left_path: std::path::PathBuf,
    pub right_path: std::path::PathBuf,
    pub key_columns: Vec<String>,
    pub is_json: bool,
    pub receipt_path: Option<std::path::PathBuf>,
    pub show_values: bool,
    pub fail_on_diff: bool,
}

/// Extract validated options from `clap::ArgMatches`.
pub fn extract_options(matches: &clap::ArgMatches) -> Result<Options> {
    debug_assert!(matches.ids().count() <= 16);
    let left =
        matches
            .get_one::<String>("left")
            .cloned()
            .ok_or_else(|| Error::InvalidArguments {
                message: "left input file is required for diff".to_string(),
            })?;
    let right =
        matches
            .get_one::<String>("right")
            .cloned()
            .ok_or_else(|| Error::InvalidArguments {
                message: "right input file is required for diff".to_string(),
            })?;
    let key_columns = matches
        .get_many::<String>("key")
        .map(|vals| vals.cloned().collect())
        .unwrap_or_default();
    let receipt_path = matches
        .get_one::<String>("receipt")
        .map(std::path::PathBuf::from);
    debug_assert_ne!(left, "");
    Ok(Options {
        left_path: std::path::PathBuf::from(left),
        right_path: std::path::PathBuf::from(right),
        key_columns,
        is_json: matches.get_flag("json"),
        receipt_path,
        show_values: matches.get_flag("show-values"),
        fail_on_diff: matches.get_flag("fail-on-diff"),
    })
}

/// Imperative shell: handle `seaglass-cli diff`.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let options = extract_options(matches)?;
    let report = run_diff(&options)?;
    if options.is_json {
        println!("{}", report.to_canonical_json());
    } else {
        print!("{}", format_text_report(&report));
    }
    if options.fail_on_diff && report.has_drift() {
        return Err(Error::DiffDriftDetected {
            summary: drift_summary(&report),
        });
    }
    Ok(())
}

/// Execute semantic table diff via `seaglass_runtime::diff` and optionally write a sealed receipt.
pub fn run_diff(options: &Options) -> Result<seaglass_runtime::diff::TableDiffReport> {
    debug_assert_ne!(options.left_path.as_os_str(), "");
    debug_assert_ne!(options.right_path.as_os_str(), "");
    if !options.left_path.is_file() {
        return Err(Error::InputFileNotFound {
            path: options.left_path.clone(),
        });
    }
    if !options.right_path.is_file() {
        return Err(Error::InputFileNotFound {
            path: options.right_path.clone(),
        });
    }
    let diff_options = seaglass_runtime::diff::TableDiffOptions {
        key_columns: options.key_columns.clone(),
        max_sample_changes: seaglass_runtime::diff::DEFAULT_MAX_SAMPLE_CHANGES,
        redact_values: !options.show_values,
    };
    let report = seaglass_runtime::diff::diff_tabular_files(
        options.left_path.as_path(),
        options.right_path.as_path(),
        &diff_options,
    )
    .map_err(|err| map_diff_error(err, &options.left_path, &options.right_path))?;

    if let Some(receipt_path) = &options.receipt_path {
        write_diff_receipt(receipt_path.as_path(), &report)?;
    }
    Ok(report)
}

fn write_diff_receipt(
    path: &std::path::Path,
    report: &seaglass_runtime::diff::TableDiffReport,
) -> Result<()> {
    let payload = report.to_canonical_json();
    std::fs::write(path, payload.as_bytes()).map_err(|err| Error::AuditReceiptWrite {
        path: path.to_path_buf(),
        source: Box::new(err),
    })
}

fn map_diff_error(
    error: seaglass_runtime::diff::TableDiffError,
    left_path: &std::path::Path,
    right_path: &std::path::Path,
) -> Error {
    match error {
        seaglass_runtime::diff::TableDiffError::InvalidKeyColumn { .. }
        | seaglass_runtime::diff::TableDiffError::MissingKeyColumn { .. } => {
            Error::InvalidArguments {
                message: error.to_string(),
            }
        }
        seaglass_runtime::diff::TableDiffError::UnsupportedFormat { .. } => {
            Error::UnsupportedInputFormat {
                path: left_path.to_path_buf(),
            }
        }
        seaglass_runtime::diff::TableDiffError::LoadFailed { side, reason } => {
            let path = if side == "right" {
                right_path.to_path_buf()
            } else {
                left_path.to_path_buf()
            };
            Error::InputDataRead {
                path,
                source: Box::new(std::io::Error::other(reason)),
            }
        }
    }
}

fn drift_summary(report: &seaglass_runtime::diff::TableDiffReport) -> String {
    format!(
        "schema(+{} -{} ~{}), rows(+{} -{} ~{} ={}), receipt=b3:{}",
        report.added_columns.len(),
        report.removed_columns.len(),
        report.type_changes.len(),
        report.added_rows,
        report.removed_rows,
        report.modified_rows,
        report.unchanged_rows,
        &report.receipt_digest_b3[..16.min(report.receipt_digest_b3.len())],
    )
}

/// Format a deterministic human-readable tabular diff summary.
pub fn format_text_report(report: &seaglass_runtime::diff::TableDiffReport) -> String {
    debug_assert_ne!(report.schema_version, "");
    debug_assert_ne!(report.receipt_digest_b3, "");
    let mut out = String::new();
    let status = if report.has_drift() {
        "DRIFT DETECTED"
    } else {
        "NO DRIFT"
    };
    out.push_str(&format!(
        "Seaglass Semantic Table Diff [{status}] ({})\n",
        report.schema_version
    ));
    out.push_str(&format!(
        "  keys             : {}\n",
        if report.key_columns.is_empty() {
            "<positional>".to_string()
        } else {
            report.key_columns.join(", ")
        }
    ));
    out.push_str(&format!("  values_redacted  : {}\n", report.redact_values));
    out.push_str(&format!(
        "  rows             : left={} right={} | +{} added, -{} removed, ~{} modified, ={} unchanged\n",
        report.left_rows,
        report.right_rows,
        report.added_rows,
        report.removed_rows,
        report.modified_rows,
        report.unchanged_rows,
    ));
    out.push_str(&format!(
        "  schema           : +{} added, -{} removed, ~{} type change(s)\n",
        report.added_columns.len(),
        report.removed_columns.len(),
        report.type_changes.len(),
    ));
    if !report.added_columns.is_empty() {
        out.push_str(&format!(
            "    added columns  : {}\n",
            report.added_columns.join(", ")
        ));
    }
    if !report.removed_columns.is_empty() {
        out.push_str(&format!(
            "    removed cols   : {}\n",
            report.removed_columns.join(", ")
        ));
    }
    for change in &report.type_changes {
        out.push_str(&format!(
            "    type change    : {} ({} -> {})\n",
            change.column, change.left_type, change.right_type
        ));
    }
    if !report.column_mutation_counts.is_empty() {
        out.push_str("  column mutations :\n");
        for (col, count) in &report.column_mutation_counts {
            out.push_str(&format!("    - {col}: {count}\n"));
        }
    }
    if !report.sample_changes.is_empty() {
        append_sample_changes(&mut out, report);
    }
    out.push_str(&format!(
        "  receipt_digest_b3: {}\n",
        report.receipt_digest_b3
    ));
    out
}

fn append_sample_changes(out: &mut String, report: &seaglass_runtime::diff::TableDiffReport) {
    debug_assert_ne!(report.sample_changes.len(), 0);
    out.push_str(&format!(
        "  sample changes ({}):\n",
        report.sample_changes.len()
    ));
    for sample in &report.sample_changes {
        let key_prefix = &sample.row_key_hash[..12.min(sample.row_key_hash.len())];
        if report.redact_values {
            out.push_str(&format!(
                "    - [{}] key={} col={} <redacted>\n",
                sample.change_kind.as_str(),
                key_prefix,
                sample.column,
            ));
        } else {
            out.push_str(&format!(
                "    - [{}] key={} col={} {:?} -> {:?}\n",
                sample.change_kind.as_str(),
                key_prefix,
                sample.column,
                sample.left_preview,
                sample.right_preview,
            ));
        }
    }
    debug_assert_ne!(out.len(), 0);
}

#[cfg(test)]
mod tests;
