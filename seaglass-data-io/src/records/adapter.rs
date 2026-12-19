//! JSON tabular materialization adapter.

use polars::prelude::{DataFrame, JsonFormat, JsonReader, PolarsResult, SerReader};

use super::facts::{JsonFormatFacts, JsonTabularLayout, detect_json_format_facts};
use super::flat::admit_flat_json_rows;
use super::json_limits::{JsonReadLimits, admit_json_read};

/// Parse bounded in-memory JSON tabular content into a DataFrame.
///
/// RT-2: the payload passes the iterative structural preflight before polars
/// sees it, so hostile nesting cannot overflow the parser stack.
pub fn read_json_to_dataframe(data: &[u8]) -> PolarsResult<DataFrame> {
    read_json_to_dataframe_with_limits(data, &JsonReadLimits::default())
}

/// Parse one JSON payload under explicit structural limits.
pub fn read_json_to_dataframe_with_limits(
    data: &[u8],
    limits: &JsonReadLimits,
) -> PolarsResult<DataFrame> {
    admit_json_read(data, limits)?;
    let facts = detect_json_format_facts(data);
    materialize_admitted_json_facts_to_dataframe(data, facts)
}

/// Materialize caller-provided JSON bytes using precomputed pure format facts.
pub fn materialize_json_facts_to_dataframe(
    data: &[u8],
    facts: JsonFormatFacts,
) -> PolarsResult<DataFrame> {
    admit_json_read(data, &JsonReadLimits::default())?;
    materialize_admitted_json_facts_to_dataframe(data, facts)
}

fn materialize_admitted_json_facts_to_dataframe(
    data: &[u8],
    facts: JsonFormatFacts,
) -> PolarsResult<DataFrame> {
    admit_flat_json_rows(data)?;
    let cursor = std::io::Cursor::new(data);
    let dataframe = JsonReader::new(cursor)
        .with_json_format(json_format_from_facts(facts))
        .infer_schema_len(None)
        .finish()?;
    ensure_flat_json_dataframe(&dataframe)?;
    Ok(dataframe)
}

/// Refuse nested Polars columns without explicit row/column selectors.
pub fn ensure_flat_json_dataframe(frame: &DataFrame) -> PolarsResult<()> {
    if frame.columns().iter().any(|column| column.dtype().is_nested()) {
        return Err(polars::prelude::PolarsError::ComputeError(
            "nested JSON columns require explicit row and column pointer mapping".into(),
        ));
    }
    Ok(())
}

/// Compatibility adapter for callers that still need Polars JSON layout values.
pub fn detect_json_format(data: &[u8]) -> JsonFormat {
    json_format_from_facts(detect_json_format_facts(data))
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every JSON layout requires an explicit Polars format mapping"
    )
)]
const fn json_format_from_facts(facts: JsonFormatFacts) -> JsonFormat {
    match facts.layout {
        JsonTabularLayout::ArrayDocument => JsonFormat::Json,
        JsonTabularLayout::NewlineDelimitedObjects => JsonFormat::JsonLines,
    }
}
