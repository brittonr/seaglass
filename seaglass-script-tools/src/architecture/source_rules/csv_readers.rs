//! A057: CSV readers refuse UTF-16/UTF-32 and CR-only input before parsing.
//!
//! Building Polars CSV read options or readers is allowed only in modules that call
//! `reject_unsupported_csv_prefix` (or `ensure_supported_csv_file`) and in the allowlist below.

const READER_CONSTRUCTORS: &[&str] = &[
    "CsvReadOptions::default()",
    "LazyCsvReader::new(",
    "CsvReader::new(",
    "CsvReadOptions{",
];
const RETURN_TYPE_ARROW: &str = "->";
const PREFIX_CHECK_CALLS: &[&str] = &[
    "reject_unsupported_csv_prefix(",
    "reject_unsupported_csv_prefix_in(",
    "ensure_supported_csv_file(",
];

/// `(path, reason)`. Entries starting with `KNOWN GAP` read operator input unchecked today and
/// are listed so the check stops new readers while those gaps are fixed.
pub(super) const ALLOWLIST: &[(&str, &str)] = &[
    (
        "seaglass-pipeline/src/cache/web.rs",
        "decodes CSV the web cache serialized itself from a DataFrame; never operator input",
    ),
    (
        "seaglass-script-tools/src/benchmark/scale/shell.rs",
        "benchmark runner reads BLAKE3-pinned benchmark datasets, not operator input",
    ),
    (
        "seaglass-data-io/src/delimited/defaults.rs",
        "KNOWN GAP: data-io options factory used by delimited/parsing.rs, formats/setup.rs and payload/parser.rs without the prefix check; seaglass-data-io cannot call seaglass-pipeline's check",
    ),
    (
        "seaglass-data-io/src/services/operations/source.rs",
        "KNOWN GAP: wasm import_csv_from_bytes reads browser uploads without the prefix check",
    ),
];

pub(super) fn findings(file: &super::SourceFile) -> Vec<super::Finding> {
    let allowlisted = ALLOWLIST
        .iter()
        .any(|(allowed_path, _reason)| *allowed_path == file.path);
    if allowlisted || calls_prefix_check(file) {
        return Vec::new();
    }
    let mut findings = Vec::with_capacity(super::FINDING_CAPACITY);
    for (line_number, line) in super::production_lines(file) {
        if let Some(constructor) = reader_constructor(line) {
            findings.push(super::finding(
                super::Rule::UncheckedCsvReader,
                &file.path,
                Some(line_number),
                format!(
                    "`{constructor}` in a module that never calls reject_unsupported_csv_prefix; check the input prefix first or read through executor::data_loading"
                ),
            ));
        }
    }
    findings
}

fn calls_prefix_check(file: &super::SourceFile) -> bool {
    let text = super::production_text(file);
    PREFIX_CHECK_CALLS.iter().any(|call| text.contains(call))
}

pub(super) fn reader_constructor(line: &str) -> Option<&'static str> {
    let compacted = super::compact(line);
    READER_CONSTRUCTORS.iter().copied().find(|constructor| {
        compacted
            .match_indices(constructor)
            .any(|(offset, _)| !compacted[..offset].ends_with(RETURN_TYPE_ARROW))
    })
}
