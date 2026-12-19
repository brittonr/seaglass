//! Generated XML tabular parsing and serialization helpers.
//!
//! This supports only the bounded XML dataset shape emitted by Seaglass XML
//! sinks. Ordered schema metadata preserves column names even for zero-row
//! datasets; legacy datasets without it infer columns from their rows. Schema
//! types remain informational: imported cells are nullable strings.
//! Completed cell buffers move into table rows; nullable-string iterators feed
//! Polars-owned columns directly without per-column reference vectors.
//! Validated opening cell names move into result cells; closing names are
//! compared as borrowed bytes against known section or field names.
//! Transient section names are validated and compared as borrowed strings;
//! only names retained in parser state or results need owned copies.
//! Exports share one XML writer over borrowed table values or DataFrame string cells.
//! Frames do not stage owned XML table/row/cell copies; other scalars format one at a time.
//! In-memory and streaming sinks share ordered metadata emission; streaming sinks
//! omit unknown final dataset counts rather than advertising premature totals.
//!
//! Arbitrary XML, external schemas, other attributes/namespaces, mixed content,
//! DTD/entity expansion, and streaming XML parsing are intentionally out of scope.

mod adapter;
mod core;
mod emit;
mod mapped;
mod model;
mod read;
#[cfg(test)]
mod tests;

pub use adapter::format_generated_xml_value;
pub use core::write_generated_xml_metadata;
pub use model::{GeneratedXmlCell, GeneratedXmlError, GeneratedXmlRow, GeneratedXmlTable};
pub use mapped::{read_mapped_xml_to_dataframe, validate_mapped_xml_selectors};
use polars::prelude::*;

/// Parse the bounded XML dataset shape emitted by Seaglass XML sinks into backend-neutral table facts.
/// Cell elements must be direct row children; nested elements return
/// [`GeneratedXmlError::UnsupportedShape`].
/// Returned names and cell text own their storage independently of the input buffer.
/// Empty element names are rejected as import errors.
/// Structural formatting whitespace is limited to XML 1.0 space, tab, CR, and LF.
/// Outside the root it must be literal whitespace; character references are rejected.
/// Literal CR and CRLF normalize to LF before references are decoded; referenced CRs remain data.
/// Cell and metadata text must contain only XML 1.0 characters, including decoded references.
/// Malformed references are rejected even in otherwise ignored metadata.
/// Metadata element names must satisfy XML 1.0 Name syntax; column names remain restricted to simple names.
/// Schema type labels remain informational but must be well-formed XML attribute values.
/// Schema attributes require quoted values and literal XML whitespace separators; duplicate/unknown keys are rejected.
/// Comments containing `--` or ending in `-` return [`GeneratedXmlError::Parse`].
/// Comment text must contain only XML 1.0 characters; references in comments remain literal.
/// XML declarations are allowed only at document start, after an optional UTF-8 BOM.
/// Declarations require a quoted `1.<digits>` version, then optional encoding and standalone fields.
/// Encoding names follow XML syntax; standalone is `yes` or `no`. Duplicate/unknown fields are rejected.
/// Literal `]]>` in character data, including metadata, returns [`GeneratedXmlError::Parse`].
/// References and comment-separated text can still yield `]]>` cell values.
pub fn parse_generated_xml_table(xml: &str) -> Result<GeneratedXmlTable, GeneratedXmlError> {
    core::parse_generated_xml_table(xml)
}

/// Serialize backend-neutral generated XML table facts to the bounded dataset shape.
/// Ordered column names are retained in schema metadata even when there are no rows.
/// Carriage returns use character references to survive XML 1.0 line-ending normalization.
/// Escaping writes borrowed text runs and replacement literals without a per-cell escape buffer.
/// Text forbidden by XML 1.0 fails with [`GeneratedXmlError::InvalidCharacter`].
pub fn render_generated_xml_table(table: &GeneratedXmlTable) -> Result<String, GeneratedXmlError> {
    core::render_generated_xml_table(table)
}

/// Parse the bounded XML dataset shape emitted by Seaglass XML sinks.
/// Reject nested cell elements, including self-closing children, rather than flattening them.
/// Empty element names are rejected as import errors.
/// Row formatting ignores only XML 1.0 space, tab, CR, and LF; cell contents are not trimmed.
/// Outside the root only literal whitespace is accepted, not character references.
/// Literal CR and CRLF normalize to LF before references are decoded; referenced CRs remain data.
/// Cell and metadata text must contain only XML 1.0 characters, including decoded references.
/// Malformed references are rejected even in otherwise ignored metadata.
/// Metadata element names must satisfy XML 1.0 Name syntax; column names remain restricted to simple names.
/// Schema type labels remain informational but must be well-formed XML attribute values.
/// Schema attributes require quoted values and literal XML whitespace separators; duplicate/unknown keys are rejected.
/// Comments containing `--` or ending in `-` return [`GeneratedXmlError::Parse`].
/// Comment text must contain only XML 1.0 characters; references in comments remain literal.
/// XML declarations are allowed only at document start, after an optional UTF-8 BOM.
/// Declarations require a quoted `1.<digits>` version, then optional encoding and standalone fields.
/// Encoding names follow XML syntax; standalone is `yes` or `no`. Duplicate/unknown fields are rejected.
/// Literal `]]>` in character data, including metadata, returns [`GeneratedXmlError::Parse`].
/// References and comment-separated text can still yield `]]>` cell values.
pub fn read_generated_xml_to_dataframe(xml: &str) -> Result<DataFrame, GeneratedXmlError> {
    read::dataframe_from_xml(xml)
}

/// Serialize a DataFrame to the bounded XML dataset shape that Seaglass reads.
/// String values become cell text, not their backend display representation.
/// Column names and string buffers are borrowed without building an intermediate owned XML table.
/// Escaping writes borrowed text runs and replacement literals without a per-cell escape buffer.
/// Text forbidden by XML 1.0 fails with [`GeneratedXmlError::InvalidCharacter`].
pub fn dataframe_to_generated_xml(dataframe: &DataFrame) -> Result<String, GeneratedXmlError> {
    emit::dataframe_to_xml(dataframe)
}

/// Write XML 1.0 cell text to an existing writer without an escape buffer.
/// Carriage returns use references; literal reference-like text remains text.
///
/// # Errors
/// Returns [`GeneratedXmlError::InvalidCharacter`] for forbidden characters or
/// [`GeneratedXmlError::Parse`] when the sink cannot be written. A partial fragment
/// may already be written; callers must discard incomplete output on error.
pub fn write_generated_xml_text<W: std::io::Write>(
    writer: &mut quick_xml::Writer<W>,
    value: &str,
) -> Result<(), GeneratedXmlError> {
    core::write_escaped_text(writer, value)
}
