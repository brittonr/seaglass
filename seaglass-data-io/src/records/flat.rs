//! Scalar-only JSON row admission before backend schema inference.
//! Streams array rows or NDJSON objects without collecting the document.

use std::collections::BTreeSet;
use polars::prelude::{PolarsError, PolarsResult};
use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

const MAX_ROWS: usize = 100_000;
const MAX_COLUMNS: usize = 256;
const MAX_CELL_BYTES: usize = 1_048_576;

struct FlatRow(BTreeSet<String>);

impl<'de> Deserialize<'de> for FlatRow {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(FlatRowVisitor)
    }
}

struct FlatRowVisitor;

impl<'de> Visitor<'de> for FlatRowVisitor {
    type Value = FlatRow;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a JSON row object with scalar fields")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
        let mut names = BTreeSet::new();
        while let Some(name) = map.next_key::<String>()? {
            if !names.insert(name) {
                return Err(M::Error::custom("duplicate JSON row column"));
            }
            if names.len() > MAX_COLUMNS {
                return Err(M::Error::custom("JSON row column budget exceeded"));
            }
            let value: Value = map.next_value()?;
            match value {
                Value::Array(_) | Value::Object(_) => {
                    return Err(M::Error::custom("nested JSON requires explicit row and column pointer mapping"));
                }
                Value::String(text) if text.len() > MAX_CELL_BYTES => {
                    return Err(M::Error::custom("JSON cell byte budget exceeded"));
                }
                _ => {}
            }
        }
        Ok(FlatRow(names))
    }
}

struct FlatRowsVisitor;

impl<'de> Visitor<'de> for FlatRowsVisitor {
    type Value = ();

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("an array of scalar JSON row objects")
    }

    fn visit_seq<S: SeqAccess<'de>>(self, mut rows: S) -> Result<Self::Value, S::Error> {
        let mut count = 0usize;
        let mut names = BTreeSet::new();
        while let Some(FlatRow(row_names)) = rows.next_element::<FlatRow>()? {
            count += 1;
            if count > MAX_ROWS {
                return Err(S::Error::custom("JSON row budget exceeded"));
            }
            names.extend(row_names);
            if names.len() > MAX_COLUMNS {
                return Err(S::Error::custom("JSON source column budget exceeded"));
            }
        }
        Ok(())
    }
}

/// Reject implicit nested/duplicate fields and cap distinct columns across
/// every row before full-file Polars schema inference. Explicit mapped JSON
/// has a separate API and budgets.
pub fn admit_flat_json_rows(data: &[u8]) -> PolarsResult<()> {
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
    let first = data.iter().copied().find(|byte| !byte.is_ascii_whitespace());
    if first == Some(b'[') {
        let mut reader = serde_json::Deserializer::from_slice(data);
        reader.deserialize_seq(FlatRowsVisitor)
            .map_err(|error| PolarsError::ComputeError(format!("Invalid flat JSON rows: {error}").into()))?;
        reader.end().map_err(|error| PolarsError::ComputeError(format!("Invalid flat JSON trailing data: {error}").into()))
    } else {
        let mut count = 0usize;
        let mut names = BTreeSet::new();
        for result in serde_json::Deserializer::from_slice(data).into_iter::<FlatRow>() {
            let FlatRow(row_names) = result.map_err(|error| {
                PolarsError::ComputeError(format!("Invalid flat NDJSON rows: {error}").into())
            })?;
            count += 1;
            if count > MAX_ROWS {
                return Err(PolarsError::ComputeError("JSON row budget exceeded".into()));
            }
            names.extend(row_names);
            if names.len() > MAX_COLUMNS {
                return Err(PolarsError::ComputeError("JSON source column budget exceeded".into()));
            }
        }
        if count == 0 {
            return Err(PolarsError::ComputeError("JSON source has no row objects".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_nested_duplicate_and_non_object_rows() {
        for bytes in [
            &br#"[{"profile":{"name":"Ada"}}]"#[..],
            &br#"[{"name":"Ada","name":"Eve"}]"#[..],
            &br#"[42]"#[..],
        ] {
            assert!(admit_flat_json_rows(bytes).is_err());
        }
    }

    #[test]
    fn accepts_scalar_array_and_ndjson_without_materializing_document() {
        admit_flat_json_rows(br#"[{"name":"Ada","n":1},{"name":"Eve","n":null}]"#).unwrap();
        admit_flat_json_rows(b"{\"name\":\"Ada\"}\n{\"name\":\"Eve\"}\n").unwrap();
    }

    #[test]
    fn distinct_columns_across_rows_obey_source_budget() {
        let rows = (0..=MAX_COLUMNS)
            .map(|index| format!("{{\"column_{index}\":1}}"))
            .collect::<Vec<_>>();
        for payload in [format!("[{}]", rows.join(",")), rows.join("\n")] {
            let error = admit_flat_json_rows(payload.as_bytes())
                .expect_err("many sparse rows must not evade the column budget");
            assert!(error.to_string().contains("JSON source column budget exceeded"));
        }
    }
}
