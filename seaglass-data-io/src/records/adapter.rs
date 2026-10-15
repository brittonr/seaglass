//! JSON tabular materialization adapter.

use polars::prelude::{DataFrame, JsonFormat, JsonReader, PolarsResult, SerReader};

use super::facts::{JsonFormatFacts, JsonTabularLayout, detect_json_format_facts};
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
    materialize_json_facts_to_dataframe(data, facts)
}

/// Materialize caller-provided JSON bytes using precomputed pure format facts.
pub fn materialize_json_facts_to_dataframe(
    data: &[u8],
    facts: JsonFormatFacts,
) -> PolarsResult<DataFrame> {
    let cursor = std::io::Cursor::new(data);
    JsonReader::new(cursor)
        .with_json_format(json_format_from_facts(facts))
        .finish()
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
