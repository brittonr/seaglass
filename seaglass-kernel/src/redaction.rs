//! Column-name policy for redacting credential and identifier values.
//!
//! Console surfaces (preview, profiles, executor diagnostics) must not print
//! cells from columns that commonly hold secrets. This module owns the marker
//! list once so every surface agrees on what counts as sensitive.

use alloc::borrow::Cow;
use alloc::format;
use alloc::string::String;

mod names;

pub use names::is_sensitive_column_name;

/// Text printed instead of a sensitive cell value.
pub const REDACTED_VALUE: &str = "[REDACTED]";

const CAST_COLUMN_MARKER: &str = " failed in column '";
const CAST_VALUES_MARKER: &str = " values: ";
/// Text Polars prints after the quoted cells of a failed cast. Each hint is longer
/// than Polars' 15-character cell display limit, so a cell cannot spoof one.
const CAST_HINT_MARKERS: [&str; 3] = [
    "\n\nYou might want to try:",
    "\n\nEnsure that all values",
    "\n\nDid not show all failed cases",
];
const PARSE_VALUE_MARKER: &str = "could not parse `";
const PARSE_DTYPE_MARKER: &str = "` as dtype `";
const PARSE_COLUMN_MARKER: &str = " at column '";
const PARSE_NUMBER_MARKER: &str = " (column number ";
const JSON_VALUE_MARKER: &str = "error deserializing value \"";
const JSON_TYPE_MARKER: &str = "\" as ";
const JSON_TRAILER_MARKER: &str = ".\n\nTry increasing";

/// Mask the cells a diagnostic quotes for a sensitive column.
///
/// Three Polars diagnostics echo data: a failed cast ("... failed in column 'c'
/// for N out of M values: [...]"), a CSV parse failure ("could not parse `v` as
/// dtype `d` at column 'c' ..."), and a JSON type mismatch ("error deserializing
/// value "v" as numeric"). The first two name the column, so their cells are
/// masked exactly when that column is sensitive. The JSON reader names no column,
/// so its value is always masked. Every other message passes through unchanged
/// and without allocating; masking is idempotent.
pub fn redact_cell_values(message: &str) -> Cow<'_, str> {
    let mut text = Cow::Borrowed(message);
    for mask in [
        mask_failed_cast_values,
        mask_unparsable_value,
        mask_undeserializable_value,
    ] {
        if let Some(masked) = mask(&text) {
            text = Cow::Owned(masked);
        }
    }
    text
}

fn mask_failed_cast_values(message: &str) -> Option<String> {
    let (head, after_column_marker) = message.split_once(CAST_COLUMN_MARKER)?;
    // The column text runs up to the values marker, so a quote inside the name
    // cannot hide a sensitive marker from the check.
    let (column, rest) = after_column_marker.split_once(CAST_VALUES_MARKER)?;
    if !is_sensitive_column_name(column) {
        return None;
    }
    let hint = CAST_HINT_MARKERS
        .iter()
        .filter_map(|marker| rest.find(marker))
        .min()
        .and_then(|at| rest.get(at..))
        .unwrap_or_default();
    Some(format!(
        "{head}{CAST_COLUMN_MARKER}{column}{CAST_VALUES_MARKER}{REDACTED_VALUE}{hint}"
    ))
}

fn mask_unparsable_value(message: &str) -> Option<String> {
    let (_, after_value_marker) = message.split_once(PARSE_VALUE_MARKER)?;
    let (value, after_value) = after_value_marker.split_once(PARSE_DTYPE_MARKER)?;
    let (_, after_column_marker) = after_value.split_once(PARSE_COLUMN_MARKER)?;
    let (column, _) = after_column_marker.split_once(PARSE_NUMBER_MARKER)?;
    if value.is_empty() || !is_sensitive_column_name(column) {
        return None;
    }
    Some(message.replace(&format!("`{value}`"), &format!("`{REDACTED_VALUE}`")))
}

fn mask_undeserializable_value(message: &str) -> Option<String> {
    // The trailer and the type are matched from the right: the quoted value is
    // arbitrary text (a nested object, a string holding either marker).
    let (head, rest) = message.split_once(JSON_VALUE_MARKER)?;
    let before_trailer = rest.get(..rest.rfind(JSON_TRAILER_MARKER)?)?;
    let tail = rest.get(before_trailer.rfind(JSON_TYPE_MARKER)?..)?;
    Some(format!("{head}{JSON_VALUE_MARKER}{REDACTED_VALUE}{tail}"))
}

#[cfg(test)]
mod tests {
    const CAST_FAILURE: &str = "conversion from `str` to `date` failed in column 'password' for 2 out of 2 values: [\"hunter2\", \"swordfish\"]\n\nYou might want to try:\n- setting `strict=False`";
    const PARSE_FAILURE: &str = "could not parse `123-45-6789` as dtype `i64` at column 'ssn' (column number 3)\n\nThe current offset in the file is 42 bytes.\n- adding `123-45-6789` to the `null_values` list.\n\nOriginal error: ```invalid digit```";
    const JSON_FAILURE: &str = "Failed to read JSON from bytes: error deserializing value \"String(\"hunter2\")\" as numeric.\n\nTry increasing `infer_schema_length` or specifying a schema.";

    fn is_untouched(message: &str) -> bool {
        matches!(super::redact_cell_values(message), super::Cow::Borrowed(_))
    }

    #[test]
    fn failed_cast_values_are_masked_for_sensitive_columns_only() {
        let masked = super::redact_cell_values(CAST_FAILURE);

        assert!(!masked.contains("hunter2"), "{masked}");
        assert!(!masked.contains("swordfish"), "{masked}");
        assert!(
            masked.contains(
                "failed in column 'password' for 2 out of 2 values: [REDACTED]\n\nYou might want to try:"
            ),
            "the column and the hint stay readable: {masked}"
        );
        assert!(is_untouched(
            &CAST_FAILURE.replace("'password'", "'nickname'")
        ));
    }

    #[test]
    fn cast_masking_survives_quotes_in_names_and_blank_lines_in_cells() {
        let hostile_cells = CAST_FAILURE.replace("\"hunter2\"", "\"ab\n\nleaky-one\"");
        let masked = super::redact_cell_values(&hostile_cells);
        assert!(
            !masked.contains("leaky-one"),
            "a blank line inside a cell must not end the masked list: {masked}"
        );
        assert!(!masked.contains("swordfish"), "{masked}");

        let quoted_name = CAST_FAILURE.replace("'password'", "'x'password'");
        let masked = super::redact_cell_values(&quoted_name);
        assert!(
            !masked.contains("hunter2"),
            "a quote inside the column name must not hide it: {masked}"
        );
    }

    #[test]
    fn unparsable_csv_values_are_masked_everywhere_they_are_quoted() {
        let masked = super::redact_cell_values(PARSE_FAILURE);

        assert!(!masked.contains("123-45-6789"), "{masked}");
        assert_eq!(masked.matches("`[REDACTED]`").count(), 2, "{masked}");
        assert!(
            masked.contains("as dtype `i64` at column 'ssn' (column number 3)"),
            "{masked}"
        );
        assert!(is_untouched(&PARSE_FAILURE.replace("'ssn'", "'zip'")));
    }

    #[test]
    fn json_type_mismatches_are_always_masked_because_no_column_is_named() {
        assert_eq!(
            super::redact_cell_values(JSON_FAILURE),
            "Failed to read JSON from bytes: error deserializing value \"[REDACTED]\" as numeric.\n\nTry increasing `infer_schema_length` or specifying a schema."
        );

        let hostile = JSON_FAILURE.replace(
            "String(\"hunter2\")",
            "Object({\"note\": String(\"a\\\" as numeric.\n\nTry increasing\"), \"age\": String(\"leaky-two\")})",
        );
        let masked = super::redact_cell_values(&hostile);
        assert!(
            !masked.contains("leaky-two"),
            "a value holding the message's own markers must stay masked: {masked}"
        );
        assert!(!masked.contains("note"), "{masked}");
        assert!(
            masked.contains("value \"[REDACTED]\" as numeric.\n\nTry increasing"),
            "{masked}"
        );
    }

    #[test]
    fn masking_twice_changes_nothing_more() {
        for message in [CAST_FAILURE, PARSE_FAILURE, JSON_FAILURE] {
            let once = super::redact_cell_values(message).into_owned();
            assert_eq!(super::redact_cell_values(&once), once);
        }
    }

    #[test]
    fn messages_that_quote_no_cells_pass_through() {
        for message in [
            "",
            "Pipeline execution failed",
            "conversion failed in column 'password' for reasons",
            "could not parse `x` as dtype `i64` with no column",
        ] {
            assert!(is_untouched(message), "{message:?} should pass through");
        }
    }
}
