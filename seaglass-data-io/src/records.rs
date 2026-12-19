//! In-memory JSON tabular parsing helpers.
//!
//! Pure byte-layout facts live in `facts`; DataFrame materialization lives in
//! the Polars adapter. Filesystem I/O belongs in the import service shell.

mod adapter;
mod facts;
mod flat;
mod json_limits;
mod mapped;
mod unique;

pub use adapter::{
    detect_json_format, ensure_flat_json_dataframe, materialize_json_facts_to_dataframe, read_json_to_dataframe,
};
pub use facts::{JsonFormatFacts, JsonTabularLayout, detect_json_format_facts};
pub use flat::admit_flat_json_rows;
pub use json_limits::{
    DEFAULT_MAX_JSON_NESTING_DEPTH, DEFAULT_MAX_JSON_SOURCE_BYTES,
    DEFAULT_MAX_JSON_STRUCTURAL_TOKENS, JsonReadLimits, JsonStructureFacts, admit_json_read,
};
pub use mapped::{read_mapped_json_to_dataframe, validate_mapped_json_selectors};

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_JSON_ROWS: usize = 2;
    const EXPECTED_JSON_COLUMNS: usize = 2;

    #[test]
    fn json_array_facts_detect_array_document() {
        let facts = detect_json_format_facts("\u{feff} \n [".as_bytes());

        assert_eq!(facts.layout, JsonTabularLayout::ArrayDocument);
        assert!(facts.has_utf8_bom);
        assert_eq!(facts.leading_byte, Some(b'['));
    }

    #[test]
    fn json_ndjson_facts_detect_object_stream() {
        let facts = detect_json_format_facts(b"\t{\"name\":\"Alice\"}\n");

        assert_eq!(facts.layout, JsonTabularLayout::NewlineDelimitedObjects);
        assert!(!facts.has_utf8_bom);
        assert_eq!(facts.leading_byte, Some(b'{'));
    }

    #[test]
    fn json_empty_facts_default_to_array_document() {
        let facts = detect_json_format_facts(b"\n\t ");

        assert_eq!(facts.layout, JsonTabularLayout::ArrayDocument);
        assert!(!facts.has_utf8_bom);
        assert_eq!(facts.leading_byte, None);
    }

    #[test]
    fn json_format_compatibility_adapter_preserves_polars_values() {
        assert!(matches!(
            detect_json_format(br#"[{"name":"Alice"}]"#),
            polars::prelude::JsonFormat::Json
        ));
        assert!(matches!(
            detect_json_format(b"{\"name\":\"Alice\"}\n"),
            polars::prelude::JsonFormat::JsonLines
        ));
    }

    #[test]
    fn json_array_content_loads_tabular_rows() {
        let data = br#"[{"name":"Alice","age":30},{"name":"Bob","age":25}]"#;

        let dataframe = read_json_to_dataframe(data).expect("JSON array should import");

        assert_eq!(dataframe.height(), EXPECTED_JSON_ROWS);
        assert_eq!(dataframe.width(), EXPECTED_JSON_COLUMNS);
        assert!(dataframe.column("name").is_ok());
        assert!(dataframe.column("age").is_ok());
    }

    #[test]
    fn json_array_facts_materialize_tabular_rows() {
        let data = br#"[{"name":"Alice","age":30},{"name":"Bob","age":25}]"#;
        let facts = detect_json_format_facts(data);

        let dataframe = materialize_json_facts_to_dataframe(data, facts)
            .expect("JSON array facts should materialize");

        assert_eq!(dataframe.height(), EXPECTED_JSON_ROWS);
        assert_eq!(dataframe.width(), EXPECTED_JSON_COLUMNS);
    }

    #[test]
    fn ndjson_content_loads_tabular_rows() {
        let data = b"{\"name\":\"Alice\",\"age\":30}\n{\"name\":\"Bob\",\"age\":25}\n";

        let dataframe = read_json_to_dataframe(data).expect("NDJSON should import");

        assert_eq!(dataframe.height(), EXPECTED_JSON_ROWS);
        assert_eq!(dataframe.width(), EXPECTED_JSON_COLUMNS);
    }

    #[test]
    fn nested_json_requires_explicit_column_paths() {
        assert!(read_json_to_dataframe(br#"[{"profile":{"name":"Ada"}}]"#).is_err());
    }

    #[test]
    fn malformed_payload_fails_closed() {
        let error =
            read_json_to_dataframe(b"[{not valid json]").expect_err("invalid JSON should fail");

        assert!(!error.to_string().is_empty());
    }

    #[test]
    fn empty_payload_fails_closed() {
        let error = read_json_to_dataframe(b"").expect_err("empty JSON should fail");

        assert!(!error.to_string().is_empty());
    }
}
