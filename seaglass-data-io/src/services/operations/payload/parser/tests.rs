use super::*;

#[test]
fn json_array_loads_tabular_rows() {
    let config = crate::services::operations::csv::options::ProcessingConfig::default();
    let result = parse_file_content(ParseFileContentRequest {
        filename: "rows.json",
        content: r#"[{"name":"Alice","age":30},{"name":"Bob","age":25}]"#,
        csv_config: &config,
    })
    .expect("JSON array content should import");

    assert_eq!(
        result.detected_format,
        crate::file::formats::FileFormat::Json
    );
    assert_eq!(result.detected_delimiter, None);
    assert_eq!(result.row_count, 2);
    assert_eq!(result.column_count, 2);
    assert!(result.dataframe.column("name").is_ok());
    assert!(result.dataframe.column("age").is_ok());
}

#[test]
fn generated_xml_loads_tabular_rows() {
    let config = crate::services::operations::csv::options::ProcessingConfig::default();
    let result = parse_file_content(ParseFileContentRequest {
            filename: "rows.xml",
            content: r#"<dataset><metadata><column_count>2</column_count><row_count>2</row_count></metadata><data><row><name>Alice</name><age>30</age></row><row><name>Bob</name><age null="true"/></row></data></dataset>"#,
            csv_config: &config,
        })
        .expect("generated XML content should import");

    assert_eq!(
        result.detected_format,
        crate::file::formats::FileFormat::Xml
    );
    assert_eq!(result.detected_delimiter, None);
    assert_eq!(result.row_count, 2);
    assert_eq!(result.column_count, 2);
    assert!(result.dataframe.column("name").is_ok());
    assert!(result.dataframe.column("age").is_ok());
}

#[test]
fn arbitrary_xml_fails_closed_instead_of_csv_fallback() {
    let config = crate::services::operations::csv::options::ProcessingConfig::default();
    let error = parse_file_content(ParseFileContentRequest {
        filename: "rows.xml",
        content: "<root><item>Alice</item></root>",
        csv_config: &config,
    })
    .expect_err("arbitrary XML should remain unsupported");

    assert!(
        matches!(error, super::ContentParseError::ParseFailed(message) if message.contains("only Seaglass-generated XML datasets"))
    );
}

#[test]
fn malformed_json_fails_closed() {
    let config = crate::services::operations::csv::options::ProcessingConfig::default();
    let error = parse_file_content(ParseFileContentRequest {
        filename: "rows.json",
        content: "[{not valid json]",
        csv_config: &config,
    })
    .expect_err("invalid JSON should fail");

    assert!(matches!(error, super::ContentParseError::ParseFailed(message) if !message.is_empty()));
}

#[test]
fn preserves_payload_rejects_before_csv_fallback_or_dataframe_materialization() {
    let config = crate::services::operations::csv::options::ProcessingConfig::default();
    for filename in ["rows.pr", "rows.prb"] {
        let error = parse_file_content(ParseFileContentRequest {
            filename,
            content: "name,age\nAlice,30\n",
            csv_config: &config,
        })
        .expect_err("Preserves payload must not materialize as CSV");

        assert!(matches!(
            error,
            super::ContentParseError::TabularDataIoUnsupported(ref message)
                if message == crate::formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
        ));
    }
}

#[test]
fn yaml_is_unsupported_instead_of_csv_fallback() {
    let config = crate::services::operations::csv::options::ProcessingConfig::default();
    let error = parse_file_content(ParseFileContentRequest {
        filename: "rows.yaml",
        content: "name: Alice",
        csv_config: &config,
    })
    .expect_err("YAML should not fall back to CSV parsing");

    assert!(matches!(
        error,
        super::ContentParseError::UnsupportedFormat(crate::file::formats::FileFormat::Yaml)
    ));
}
