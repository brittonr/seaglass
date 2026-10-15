//! In-memory generated XML tabular parsing helpers.
//!
//! This supports only the bounded XML dataset shape emitted by Seaglass XML
//! sinks. Arbitrary XML, external schemas, attributes/namespaces, mixed
//! content, DTD/entity expansion, and streaming XML are intentionally out of
//! scope.

mod adapter;
mod core;
mod emit;
mod model;
mod read;
#[cfg(test)]
mod tests;

pub use model::{GeneratedXmlCell, GeneratedXmlError, GeneratedXmlRow, GeneratedXmlTable};
use polars::prelude::*;

/// Parse the bounded XML dataset shape emitted by Seaglass XML sinks into backend-neutral table facts.
pub fn parse_generated_xml_table(xml: &str) -> Result<GeneratedXmlTable, GeneratedXmlError> {
    core::parse_generated_xml_table(xml)
}

/// Serialize backend-neutral generated XML table facts to the bounded dataset shape.
pub fn render_generated_xml_table(table: &GeneratedXmlTable) -> Result<String, GeneratedXmlError> {
    core::render_generated_xml_table(table)
}

/// Parse the bounded XML dataset shape emitted by Seaglass XML sinks.
pub fn read_generated_xml_to_dataframe(xml: &str) -> Result<DataFrame, GeneratedXmlError> {
    read::dataframe_from_xml(xml)
}

/// Serialize a DataFrame to the bounded XML dataset shape that Seaglass reads.
pub fn dataframe_to_generated_xml(dataframe: &DataFrame) -> Result<String, GeneratedXmlError> {
    emit::dataframe_to_xml(dataframe)
}
