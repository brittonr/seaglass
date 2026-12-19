//! Pure CSV header validation, duplicate-column warnings, and delimiter hints.

use std::io::Read as _;

type LoadConfig = super::super::data_loading::DataLoadConfig;

const CSV_HEADER_PROBE_LIMIT_BYTES: u64 = 1 << 20;

/// Reject a CSV header with an empty column name before execution.
pub fn validate_csv_input_header(path: &std::path::Path, separator: u8) -> Result<(), String> {
    let label = input_file_label(path);
    debug_assert_ne!(label.len(), 0);
    let mut file =
        std::fs::File::open(path).map_err(|error| format!("Failed to open CSV file: {error}"))?;
    let mut prefix = Vec::with_capacity(super::super::data_loading::CSV_PROJECTION_PROBE_BYTES);
    file.by_ref()
        .take(CSV_HEADER_PROBE_LIMIT_BYTES)
        .read_to_end(&mut prefix)
        .map_err(|error| format!("Failed to read CSV file: {error}"))?;
    let Some(names) = super::super::lex::csv_header_names(
        &prefix,
        super::super::lex::CsvHeaderSyntax {
            separator: separator,
            quote: b'"',
        },
    ) else {
        return Ok(());
    };
    debug_assert_ne!(names.len(), 0);
    if names.iter().any(|name| name.trim().is_empty()) {
        return Err(format!(
            "CSV input '{label}' has an empty column name; remove the extra delimiter or name the column"
        ));
    }
    Ok(())
}

/// Warn about CSV headers Polars renamed because an earlier column had the same name.
pub(crate) fn warn_duplicated_raw_csv_headers(
    label: &str,
    path: &std::path::Path,
    config: &LoadConfig,
) {
    debug_assert_ne!(label.len(), 0);
    if !config.has_header {
        return;
    }
    for warning in csv_header_name_warnings(path, config.csv_delimiter) {
        tracing::warn!("{warning}");
    }
}

/// Warnings for CSV headers that name a repeated column or lookalike whitespace variants.
pub fn csv_header_name_warnings(path: &std::path::Path, separator: u8) -> Vec<String> {
    let label = input_file_label(path);
    let Some(headers) = csv_raw_header_names(path, separator) else {
        return Vec::new();
    };
    debug_assert_ne!(label.len(), 0);
    let duplicates = duplicated_raw_csv_headers(&headers);
    let variants = whitespace_variant_csv_headers(&headers);
    let mut warnings = Vec::with_capacity(
        duplicates
            .len()
            .saturating_add(variants.len())
            .saturating_add(1),
    );
    for (name, renamed) in duplicates {
        warnings.push(format!(
            "CSV input '{label}' repeats the column name '{name}'; the repeat loads as \
             '{renamed}', so steps and rules that name '{name}' read only the first. \
             Rename one of them in the file"
        ));
    }
    for (first, second) in variants {
        warnings.push(format!(
            "CSV input '{label}' has column names '{first}' and '{second}' that differ only \
             by surrounding whitespace; address them exactly as written"
        ));
    }
    if let Some(other) = other_csv_delimiter(&headers, separator) {
        warnings.push(format!(
            "CSV input '{label}' loads as one column, but its header contains '{}'; if the \
             file separates fields with it, set io.delimiter = \"{}\"",
            other.escape_default(),
            match other {
                '\t' => "tab",
                ';' => "semicolon",
                _ => "pipe",
            }
        ));
    }
    debug_assert!(warnings.len() <= headers.len().saturating_mul(2).saturating_add(1));
    warnings
}

pub fn other_csv_delimiter(headers: &[String], separator: u8) -> Option<char> {
    let [header] = headers else { return None };
    [';', '\t', '|']
        .into_iter()
        .filter(|candidate| u8::try_from(*candidate).ok() != Some(separator))
        .find(|candidate| header.contains(*candidate))
}

pub(in crate::executor) fn whitespace_variant_csv_headers(
    headers: &[String],
) -> Vec<(String, String)> {
    let mut first_by_trimmed = std::collections::BTreeMap::<&str, &str>::new();
    let mut variants = Vec::with_capacity(headers.len());
    for header in headers {
        let trimmed = header.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(first) = first_by_trimmed.insert(trimmed, header.as_str()) {
            if first != header {
                variants.push((first.to_string(), header.clone()));
            }
        }
    }
    variants
}

/// The CSV header's column names as a load names them, or `None` when unreadable or duplicated.
pub fn csv_input_column_names(path: &std::path::Path, separator: u8) -> Option<Vec<String>> {
    let headers = csv_raw_header_names(path, separator)?;
    duplicated_raw_csv_headers(&headers)
        .is_empty()
        .then_some(headers)
}

fn csv_raw_header_names(path: &std::path::Path, separator: u8) -> Option<Vec<String>> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut prefix = Vec::with_capacity(super::super::data_loading::CSV_PROJECTION_PROBE_BYTES);
    file.by_ref()
        .take(CSV_HEADER_PROBE_LIMIT_BYTES)
        .read_to_end(&mut prefix)
        .ok()?;
    super::super::lex::csv_header_names(
        &prefix,
        super::super::lex::CsvHeaderSyntax {
            separator: separator,
            quote: b'"',
        },
    )
}

/// Pure: `(name, renamed)` for each raw CSV header Polars repeats.
pub(in crate::executor) fn duplicated_raw_csv_headers(headers: &[String]) -> Vec<(String, String)> {
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    let mut duplicates = Vec::with_capacity(headers.len());
    for header in headers {
        let count = counts.entry(header.as_str()).or_insert(0);
        if *count > 0 {
            let suffix = count.saturating_sub(1);
            duplicates.push((header.clone(), format!("{header}_duplicated_{suffix}")));
        }
        *count = count.saturating_add(1);
    }
    duplicates
}

/// The file name of an input path, for diagnostics that must not print private directories.
pub(crate) fn input_file_label(path: &std::path::Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}
