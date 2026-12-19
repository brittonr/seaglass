//! Explicit, bounded JSON row/column selection. No implicit nested flattening.

use std::borrow::Cow;
use std::collections::BTreeMap;
use polars::prelude::{Column, DataFrame, NamedFrom, PolarsError, PolarsResult, Series};
use serde_json::value::RawValue;

use super::json_limits::{JsonReadLimits, admit_json_read};
use super::unique::admit_unique_json_objects;

const MAX_MAPPED_BYTES: u64 = 16 * 1_048_576;
const MAX_MAPPED_ROWS: usize = 100_000;
const MAX_MAPPED_COLUMNS: usize = 256;
const MAX_MAPPED_CELLS: usize = 1_000_000;
const MAX_CELL_BYTES: usize = 1_048_576;

fn invalid(message: impl Into<String>) -> PolarsError {
    PolarsError::ComputeError(message.into().into())
}

fn validate_pointer(pointer: &str) -> PolarsResult<()> {
    if !pointer.is_empty() && !pointer.starts_with('/') {
        return Err(invalid("JSON selectors must be RFC 6901 pointers (empty for root)"));
    }
    if pointer.len() > 1024 || pointer.split('/').count() > 32 {
        return Err(invalid("JSON selector length/depth budget exceeded"));
    }
    for segment in pointer.split('/').skip(1) {
        let bytes = segment.as_bytes();
        for index in 0..bytes.len() {
            if bytes[index] == b'~' && !matches!(bytes.get(index + 1), Some(b'0' | b'1')) {
                return Err(invalid("invalid JSON pointer escape"));
            }
        }
    }
    Ok(())
}

fn pointer_segments(pointer: &str) -> Vec<Cow<'_, str>> {
    pointer
        .split('/')
        .skip(1)
        .map(|segment| {
            if segment.contains('~') {
                Cow::Owned(segment.replace("~1", "/").replace("~0", "~"))
            } else {
                Cow::Borrowed(segment)
            }
        })
        .collect()
}

fn raw_pointer_value<'a, 'p>(
    mut value: &'a RawValue,
    segments: impl Iterator<Item = &'p str>,
) -> PolarsResult<Option<&'a RawValue>> {
    for segment in segments {
        value = match value.get().trim_start().as_bytes().first() {
            Some(b'{') => {
                let fields: BTreeMap<String, &'a RawValue> = serde_json::from_str(value.get())
                    .map_err(|error| invalid(format!("Invalid mapped JSON: {error}")))?;
                match fields.get(segment).copied() {
                    Some(child) => child,
                    None => return Ok(None),
                }
            }
            Some(b'[') => {
                let items: Vec<&'a RawValue> = serde_json::from_str(value.get())
                    .map_err(|error| invalid(format!("Invalid mapped JSON: {error}")))?;
                match segment.parse::<usize>().ok().and_then(|index| items.get(index).copied()) {
                    Some(child) => child,
                    None => return Ok(None),
                }
            }
            _ => return Ok(None),
        };
    }
    Ok(Some(value))
}

fn mapped_scalar(value: &RawValue, name: &str) -> PolarsResult<Option<String>> {
    let raw = value.get().trim();
    match raw.as_bytes().first() {
        Some(b'n') => Ok(None),
        Some(b'"') => serde_json::from_str(raw)
            .map(Some)
            .map_err(|error| invalid(format!("Invalid mapped JSON string: {error}"))),
        Some(b't' | b'f' | b'-' | b'0'..=b'9') => Ok(Some(raw.to_string())),
        Some(b'[' | b'{') => Err(invalid(format!("Mapped JSON column {name} selects a compound value"))),
        _ => Err(invalid("Invalid mapped JSON scalar")),
    }
}

/// Select an array of row objects with an RFC 6901 pointer ("" selects the
/// root array). Column paths are RFC 6901 pointers relative to each row; only
/// scalars or null are admissible. Missing paths and compound cells fail closed.
/// Values are represented as UTF-8 strings (no lossy schema inference).
fn validate_mapped_json_selectors_inner(
    row_pointer: &str,
    column_paths: &BTreeMap<String, String>,
) -> PolarsResult<()> {
    if column_paths.is_empty() || column_paths.len() > MAX_MAPPED_COLUMNS || column_paths.keys().any(String::is_empty) {
        return Err(invalid("JSON mapping requires 1..=256 nonempty column names"));
    }
    validate_pointer(row_pointer)?;
    for pointer in column_paths.values() {
        validate_pointer(pointer)?;
    }
    Ok(())
}

/// Validate the static shape of an explicit JSON mapping without reading a document:
/// 1..=256 nonempty column names whose values are RFC 6901 pointers, and a row
/// pointer that is well formed (the empty string selects the root array).
pub fn validate_mapped_json_selectors(
    row_pointer: &str,
    column_paths: &BTreeMap<String, String>,
) -> Result<(), String> {
    validate_mapped_json_selectors_inner(row_pointer, column_paths).map_err(|error| error.to_string())
}

pub fn read_mapped_json_to_dataframe(
    bytes: &[u8],
    row_pointer: &str,
    column_paths: &BTreeMap<String, String>,
) -> PolarsResult<DataFrame> {
    validate_mapped_json_selectors_inner(row_pointer, column_paths)?;
    let limits = JsonReadLimits {
        max_source_bytes: MAX_MAPPED_BYTES,
        max_nesting_depth: 64,
        max_structural_tokens: 1_000_000,
    };
    admit_json_read(bytes, &limits)?;
    admit_unique_json_objects(bytes)?;
    let document: &RawValue = serde_json::from_slice(bytes)
        .map_err(|error| invalid(format!("Invalid mapped JSON: {error}")))?;
    let row_segments = pointer_segments(row_pointer);
    let row_pointer_label = readable_pointer(row_pointer);
    let selected = raw_pointer_value(
        document,
        row_segments.iter().map(|segment| segment.as_ref()),
    )?
    .ok_or_else(|| invalid(format!("JSON row pointer must select an array: {row_pointer_label}")))?;
    if !selected.get().trim_start().starts_with('[') {
        return Err(invalid(format!(
            "JSON row pointer must select an array: {row_pointer_label}"
        )));
    }
    let rows: Vec<&RawValue> = serde_json::from_str(selected.get())
        .map_err(|error| invalid(format!("Invalid mapped JSON: {error}")))?;
    if rows.len() > MAX_MAPPED_ROWS || rows.len().saturating_mul(column_paths.len()) > MAX_MAPPED_CELLS {
        return Err(invalid("JSON mapped row/cell budget exceeded"));
    }
    let row_count = rows.len();
    let mut columns = column_paths
        .iter()
        .map(|(name, pointer)| {
            (
                name.as_str(),
                pointer.as_str(),
                pointer_segments(pointer),
                Vec::with_capacity(rows.len()),
            )
        })
        .collect::<Vec<_>>();
    for (row_index, row) in rows.iter().enumerate() {
        if !row.get().trim_start().starts_with('{') {
            return Err(invalid("JSON mapped rows must be objects"));
        }
        let fields: BTreeMap<String, &RawValue> = serde_json::from_str(row.get())
            .map_err(|error| invalid(format!("Invalid mapped JSON: {error}")))?;
        for (name, pointer, segments, values) in &mut columns {
            let selected = match segments.split_first() {
                None => Some(*row),
                Some((first, remaining)) => match fields.get(first.as_ref()).copied() {
                    Some(value) => raw_pointer_value(
                        value,
                        remaining.iter().map(|segment| segment.as_ref()),
                    )?,
                    None => None,
                },
            };
            let scalar = mapped_scalar(
                selected.ok_or_else(|| {
                    invalid(format!(
                        "Missing mapped JSON column path for column '{name}': {} (data row {})",
                        readable_pointer(pointer),
                        row_index.saturating_add(1)
                    ))
                })?,
                name,
            )?;
            if scalar.as_ref().is_some_and(|value| value.len() > MAX_CELL_BYTES) {
                return Err(invalid("JSON mapped cell byte budget exceeded"));
            }
            values.push(scalar);
        }
    }
    let columns = columns
        .into_iter()
        .map(|(name, _, _, values)| Column::from(Series::new(name.into(), values)))
        .collect();
    DataFrame::new(row_count, columns)
}

/// Functional core: a JSON pointer as a dotted path.
///
/// Diagnostics are published in audit receipts, which withhold any text that holds an
/// absolute path, so a leading `/` would hide the cause: `/data/rows` reads as
/// `data.rows` instead.
fn readable_pointer(pointer: &str) -> String {
    pointer.trim_start_matches('/').replace('/', ".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_rows_require_explicit_scalar_paths() {
        let mut columns = BTreeMap::new();
        columns.insert("name".into(), "/person/name".into());
        columns.insert("score".into(), "/score".into());
        let bytes = br#"{"result":{"rows":[{"person":{"name":"Ada"},"score":3},{"person":{"name":"Grace"},"score":null}]}}"#;
        let frame = read_mapped_json_to_dataframe(bytes, "/result/rows", &columns).unwrap();
        assert_eq!(frame.height(), 2);
        assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("Ada"));
        assert_eq!(frame.column("score").unwrap().str().unwrap().get(1), None);
    }

    #[test]
    fn pointer_diagnostics_name_the_path_without_a_leading_slash() {
        // Audit receipts withhold any diagnostic that looks like it holds an absolute path,
        // so a JSON pointer shown as `/nope` hid the cause from the operator.
        let mut columns = BTreeMap::new();
        columns.insert("id".into(), "/nope".into());
        let bytes = br#"[{"id":1}]"#;

        let missing = read_mapped_json_to_dataframe(bytes, "", &columns).unwrap_err();
        assert!(
            missing
                .to_string()
                .contains("Missing mapped JSON column path for column 'id': nope (data row 1)"),
            "{missing}"
        );

        // A path present in the first row but absent later names the failing row.
        let bytes = br#"[{"id":1},{}]"#;
        let mut present_first_row = BTreeMap::new();
        present_first_row.insert("id".into(), "/id".into());
        let later =
            read_mapped_json_to_dataframe(bytes, "", &present_first_row).unwrap_err();
        assert!(
            later
                .to_string()
                .contains("Missing mapped JSON column path for column 'id': id (data row 2)"),
            "{later}"
        );

        let not_array = read_mapped_json_to_dataframe(bytes, "/data", &columns).unwrap_err();
        assert!(
            not_array
                .to_string()
                .contains("JSON row pointer must select an array: data"),
            "{not_array}"
        );
    }

    #[test]
    fn missing_or_compound_values_cannot_silently_flatten() {
        let mut columns = BTreeMap::new();
        columns.insert("profile".into(), "/person".into());
        let bytes = br#"[{"person":{"name":"Ada"}}]"#;
        assert!(read_mapped_json_to_dataframe(bytes, "", &columns).is_err());
        columns.insert("profile".into(), "/absent".into());
        assert!(read_mapped_json_to_dataframe(bytes, "", &columns).is_err());
    }
    #[test]
    fn repeated_nested_json_keys_are_ambiguous_and_rejected() {
        let columns = BTreeMap::from([("name".into(), "/person/name".into())]);
        let duplicate = br#"{"rows":[{"person":{"name":"Ada","name":"Eve"}}]}"#;
        let error = read_mapped_json_to_dataframe(duplicate, "/rows", &columns)
            .expect_err("mapping must not silently take the last repeated object key");
        assert!(error.to_string().contains("duplicate JSON object key"));
        let escaped_alias = br#"{"rows":[{"person":{"name":"Ada, Lovelace","\u006eame":"Eve"}}]}"#;
        let error = read_mapped_json_to_dataframe(escaped_alias, "/rows", &columns)
            .expect_err("escaped equivalent keys must not select an ambiguous value");
        assert!(error.to_string().contains("duplicate JSON object key"));
    }

    #[test]
    fn mapped_numeric_identifiers_decimals_and_exponents_keep_their_original_digits() {
        let columns = BTreeMap::from([
            ("id".into(), "/id".into()),
            ("amount".into(), "/amount".into()),
            ("exponent".into(), "/exponent".into()),
        ]);
        let bytes = br#"{"rows":[{"id":18446744073709551617,"amount":1.234567890123456789,"exponent":1e400}]}"#;
        let frame = read_mapped_json_to_dataframe(bytes, "/rows", &columns).unwrap();
        assert_eq!(
            frame.column("id").unwrap().str().unwrap().get(0),
            Some("18446744073709551617"),
        );
        assert_eq!(
            frame.column("amount").unwrap().str().unwrap().get(0),
            Some("1.234567890123456789"),
        );
        assert_eq!(
            frame.column("exponent").unwrap().str().unwrap().get(0),
            Some("1e400"),
        );
    }

    #[test]
    fn mapped_pointers_decode_escaped_keys_and_array_indices_without_rounding() {
        let columns = BTreeMap::from([
            ("name".into(), "/profile~0name/names/0".into()),
            ("identifier".into(), "/numeric/0".into()),
        ]);
        let bytes = br#"{"r/ows":[{"profile~name":{"names":["Ada"]},"numeric":[18446744073709551617]}]}"#;
        let frame = read_mapped_json_to_dataframe(bytes, "/r~1ows", &columns).unwrap();
        assert_eq!(frame.column("name").unwrap().str().unwrap().get(0), Some("Ada"));
        assert_eq!(
            frame.column("identifier").unwrap().str().unwrap().get(0),
            Some("18446744073709551617"),
        );
    }

}
