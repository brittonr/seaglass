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

#[test]
fn csv_disabled_quote_handling_preserves_literal_field_boundaries() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        quote_char: None,
        ..Default::default()
    };
    let result = parse_file_content(ParseFileContentRequest {
        filename: "literal.csv",
        content: "left,middle,right\nAda,\"red,blue\"\n",
        csv_config: &config,
    })
    .expect("disabled quote handling must treat every separator literally");

    assert_eq!(result.dataframe.shape(), (1, 3));
    assert_eq!(
        result
            .dataframe
            .column("middle")
            .expect("middle column")
            .str()
            .expect("middle string values")
            .get(0),
        Some("\"red")
    );
    assert_eq!(
        result
            .dataframe
            .column("right")
            .expect("right column")
            .str()
            .expect("right string values")
            .get(0),
        Some("blue\"")
    );
}

#[test]
fn csv_disabled_quote_handling_accepts_unmatched_literal_quotes() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        quote_char: None,
        ..Default::default()
    };
    let dataframe = parse_csv_from_string("name,note\nAda,\"literal\n", &config)
        .expect("an unmatched quote is literal data when quote handling is disabled");

    assert_eq!(dataframe.shape(), (1, 2));
    assert_eq!(
        dataframe
            .column("note")
            .expect("note column")
            .str()
            .expect("literal note string values")
            .get(0),
        Some("\"literal")
    );
}

#[test]
fn csv_auto_delimiter_ignores_quoted_separator_candidates() {
    let config = crate::services::operations::csv::options::ProcessingConfig::default();
    for (content, separator, note) in [
        (
            "name,note\nZoë,\"red;blue;green;gold\"\n",
            ',',
            "red;blue;green;gold",
        ),
        (
            "name\tnote\nZoë\t\"red|blue|green|gold\"\n",
            '\t',
            "red|blue|green|gold",
        ),
        (
            "name;note\nZoë;\"red,blue,green,gold\"\n",
            ';',
            "red,blue,green,gold",
        ),
        (
            "name|note\nZoë|\"red\tblue\tgreen\tgold\"\n",
            '|',
            "red\tblue\tgreen\tgold",
        ),
    ] {
        let result = parse_file_content(ParseFileContentRequest {
            filename: "auto.csv",
            content,
            csv_config: &config,
        })
        .expect("quoted payload punctuation must not select the file delimiter");

        assert_eq!(result.dataframe.shape(), (1, 2));
        assert_eq!(result.detected_delimiter, Some(separator));
        assert_eq!(
            result
                .dataframe
                .column("note")
                .expect("note column")
                .str()
                .expect("note string values")
                .get(0),
            Some(note)
        );
    }
}

#[test]
fn csv_auto_delimiter_preserves_nul_field_data() {
    let config = crate::services::operations::csv::options::ProcessingConfig::default();
    let result = parse_file_content(ParseFileContentRequest {
        filename: "nul.csv",
        content: "field_name;other_field\n\"left\0right\";safe\n\0;next\n",
        csv_config: &config,
    })
    .expect("embedded NUL bytes must remain CSV field data");

    assert_eq!(result.detected_delimiter, Some(';'));
    assert_eq!(result.dataframe.shape(), (2, 2));
    let values = result
        .dataframe
        .column("field_name")
        .expect("field column")
        .str()
        .expect("text values");
    assert_eq!(
        [values.get(0), values.get(1)],
        [Some("left\0right"), Some("\0")]
    );
}

#[test]
fn csv_auto_delimiter_respects_custom_quote_character() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        quote_char: Some(b'\''),
        ..Default::default()
    };
    let dataframe = parse_csv_from_string("name,note\nZoë,'red;blue;green;gold'\n", &config)
        .expect("custom quoted payloads must not change the detected delimiter");

    assert_eq!(dataframe.shape(), (1, 2));
    assert_eq!(
        dataframe
            .column("note")
            .expect("note column")
            .str()
            .expect("note string values")
            .get(0),
        Some("red;blue;green;gold")
    );
}

#[test]
fn csv_auto_delimiter_ignores_multiline_escaped_quote_payload() {
    let config = crate::services::operations::csv::options::ProcessingConfig::default();
    let dataframe =
        parse_csv_from_string("name,note\nZoë,\"red\"\";\nblue;\ngreen;gold\"\n", &config)
            .expect("escaped quotes and physical newlines must keep payload separators quoted");

    assert_eq!(dataframe.shape(), (1, 2));
    assert_eq!(
        dataframe
            .column("note")
            .expect("note column")
            .str()
            .expect("note string values")
            .get(0),
        Some("red\";\nblue;\ngreen;gold")
    );
}

#[test]
fn csv_auto_delimiter_counts_literal_quotes_when_quote_handling_is_disabled() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        quote_char: None,
        ..Default::default()
    };
    let dataframe = parse_csv_from_string(
        "left;one,middle;two,right;three\nAda,\"red,blue\"\n",
        &config,
    )
    .expect("disabled quote handling must count separators between literal quotes");

    assert_eq!(dataframe.shape(), (1, 3));
    assert_eq!(
        dataframe
            .column("middle;two")
            .expect("literal header name")
            .str()
            .expect("literal string values")
            .get(0),
        Some("\"red")
    );
}

#[test]
fn csv_custom_delimiter_requires_a_value() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        delimiter_mode: crate::services::operations::csv::options::DelimiterMode::Custom,
        custom_delimiter: None,
        ..Default::default()
    };
    let error = parse_csv_from_string("name,note\nAda,red\n", &config)
        .expect_err("missing custom delimiters must reject without panicking");

    assert!(matches!(error, ContentParseError::EmptyCustomDelimiter));
}

#[test]
fn csv_custom_delimiter_rejects_multiple_bytes() {
    for delimiter in ["::", "é"] {
        let config = crate::services::operations::csv::options::ProcessingConfig {
            delimiter_mode: crate::services::operations::csv::options::DelimiterMode::Custom,
            custom_delimiter: Some(delimiter.to_string()),
            ..Default::default()
        };
        let error = parse_csv_from_string("name,note\nAda,red\n", &config)
            .expect_err("custom delimiters must not truncate ASCII strings or UTF-8 scalars");

        assert!(matches!(error, ContentParseError::InvalidCustomDelimiter));
    }
}

#[test]
fn csv_schema_inference_without_limit_reads_late_values() {
    const PREFIX_ROWS: usize = 128;
    let mut content =
        String::with_capacity("reading\n".len() + PREFIX_ROWS * "1\n".len() + "late-text\n".len());
    content.push_str("reading\n");
    for _ in 0..PREFIX_ROWS {
        content.push_str("1\n");
    }
    content.push_str("late-text\n");
    let config = crate::services::operations::csv::options::ProcessingConfig {
        infer_schema_rows: None,
        ..Default::default()
    };
    let result = parse_file_content(ParseFileContentRequest {
        filename: "readings.csv",
        content: &content,
        csv_config: &config,
    })
    .expect("unlimited inference must include late values when choosing the column type");

    assert_eq!(result.dataframe.shape(), (PREFIX_ROWS + 1, 1));
    let readings = result
        .dataframe
        .column("reading")
        .expect("reading column")
        .str()
        .expect("full inference must promote the mixed column to text");
    assert_eq!(readings.get(0), Some("1"));
    assert_eq!(readings.get(PREFIX_ROWS), Some("late-text"));
}

#[test]
fn csv_schema_inference_explicit_limit_stays_bounded() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        infer_schema_rows: Some(1),
        ..Default::default()
    };
    let error = parse_csv_from_string("reading\n1\nlate-text\n", &config)
        .expect_err("a finite schema sample must not silently infer from later records");

    assert!(matches!(error, ContentParseError::ParseFailed(_)));
}

#[test]
fn csv_type_inference_disabled_preserves_strings_and_nulls() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        override_type_inference: Some(false),
        infer_schema_rows: Some(1),
        null_values: vec!["NULL".to_string()],
        ..Default::default()
    };
    let result = parse_file_content(ParseFileContentRequest {
        filename: "accounts.csv",
        content: "account,reading,active\n00123,1.00,true\nNULL,not-a-number,false\n",
        csv_config: &config,
    })
    .expect("disabled inference must not reject out-of-sample type changes");

    assert_eq!(result.dataframe.shape(), (2, 3));
    for (name, expected) in [
        ("account", [Some("00123"), None]),
        ("reading", [Some("1.00"), Some("not-a-number")]),
        ("active", [Some("true"), Some("false")]),
    ] {
        let values = result
            .dataframe
            .column(name)
            .expect("imported column")
            .str()
            .expect("disabled inference must keep every column as strings");
        assert_eq!(values.get(0), expected[0], "{name} first row");
        assert_eq!(values.get(1), expected[1], "{name} second row");
    }
}

#[test]
fn csv_type_inference_enabled_retains_typed_columns() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        override_type_inference: Some(true),
        infer_schema_rows: Some(1),
        ..Default::default()
    };
    let dataframe = parse_csv_from_string(
        "account,reading,active\n00123,1.25,true\n00456,2.50,false\n",
        &config,
    )
    .expect("enabled inference must still infer numeric and boolean column types");

    let account = dataframe
        .column("account")
        .expect("account column")
        .i64()
        .expect("integer account");
    let reading = dataframe
        .column("reading")
        .expect("reading column")
        .f64()
        .expect("decimal reading");
    let active = dataframe
        .column("active")
        .expect("active column")
        .bool()
        .expect("boolean active");
    assert_eq!(account.get(0), Some(123));
    assert_eq!(account.get(1), Some(456));
    assert_eq!(reading.get(0), Some(1.25));
    assert_eq!(reading.get(1), Some(2.5));
    assert_eq!(active.get(0), Some(true));
    assert_eq!(active.get(1), Some(false));
}

#[test]
fn csv_auto_delimiter_comments_do_not_consume_sample_budget() {
    const COMMENT_LINES: usize = 12;
    const PREFIX: &str = "\u{feff}# report,a,b,c,d,e,\"unmatched\n";
    const COMMENT: &str = "# generated metadata\n";
    const DATA: &str = "name|note\nZoë|safe\n";
    let mut content =
        String::with_capacity(PREFIX.len() + COMMENT_LINES * COMMENT.len() + DATA.len());
    content.push_str(PREFIX);
    for _ in 0..COMMENT_LINES {
        content.push_str(COMMENT);
    }
    content.push_str(DATA);
    let config = crate::services::operations::csv::options::ProcessingConfig {
        comment_char: Some(b'#'),
        ..Default::default()
    };
    let result = parse_file_content(ParseFileContentRequest {
        filename: "report.csv",
        content: &content,
        csv_config: &config,
    })
    .expect("comment preambles must not hide the tabular delimiter");

    assert_eq!(result.dataframe.shape(), (1, 2));
    assert_eq!(result.detected_delimiter, Some('|'));
    assert_eq!(
        result
            .dataframe
            .column("note")
            .expect("note column")
            .str()
            .expect("note strings")
            .get(0),
        Some("safe"),
    );
}

#[test]
fn csv_auto_delimiter_comments_inside_quotes_remain_field_data() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        comment_char: Some(b'#'),
        ..Default::default()
    };
    let result = parse_file_content(ParseFileContentRequest {
        filename: "report.csv",
        content: "# report\nname,note\nAda,\"head\n#literal\"\nBob,\"red;blue;green;gold\"\n",
        csv_config: &config,
    })
    .expect("comment-looking quoted lines must retain their closing quotes");

    assert_eq!(result.dataframe.shape(), (2, 2));
    assert_eq!(result.detected_delimiter, Some(','));
    let notes = result
        .dataframe
        .column("note")
        .expect("note column")
        .str()
        .expect("note strings");
    assert_eq!(notes.get(0), Some("head\n#literal"));
    assert_eq!(notes.get(1), Some("red;blue;green;gold"));
}

#[test]
fn csv_auto_delimiter_blank_preamble_does_not_consume_sample_budget() {
    const BLANK_LINES: usize = 12;
    let config = crate::services::operations::csv::options::ProcessingConfig::default();
    for (eol, bom, table, separator) in [
        ("\n", "", "name;note\nZoë;safe\n", ';'),
        ("\r\n", "\u{feff}", "name\tnote\r\nZoë\tsafe\r\n", '\t'),
    ] {
        let mut content = String::with_capacity(bom.len() + BLANK_LINES * eol.len() + table.len());
        content.push_str(bom);
        for _ in 0..BLANK_LINES {
            content.push_str(eol);
        }
        content.push_str(table);
        let result = parse_file_content(ParseFileContentRequest {
            filename: "blank-preamble.csv",
            content: &content,
            csv_config: &config,
        })
        .expect("empty preamble lines must not hide the tabular delimiter");

        assert_eq!(result.dataframe.shape(), (1, 2));
        assert_eq!(result.detected_delimiter, Some(separator));
        assert_eq!(
            result
                .dataframe
                .column("note")
                .expect("note column")
                .str()
                .expect("note strings")
                .get(0),
            Some("safe"),
        );
    }
}

#[test]
fn csv_auto_delimiter_blank_looking_tsv_keeps_empty_fields() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        has_header: false,
        ..Default::default()
    };
    let result = parse_file_content(ParseFileContentRequest {
        filename: "empty-fields.tsv",
        content: "\t\n",
        csv_config: &config,
    })
    .expect("a tab-only record still contains two empty fields");

    assert_eq!(result.dataframe.shape(), (1, 2));
    assert_eq!(result.detected_delimiter, Some('\t'));
}

#[test]
fn csv_auto_delimiter_skipped_records_follow_header_and_comment_policy() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        skip_rows: 2,
        comment_char: Some(b'#'),
        ..Default::default()
    };
    let result = parse_file_content(ParseFileContentRequest {
        filename: "preamble.csv",
        content: "\n\r\n# ignored \"stray\n\nmetadata,a,b,c,d\nname;note\nZoë;safe\n",
        csv_config: &config,
    })
    .expect("only the blank record after the comment and the metadata count toward skip_rows");

    assert_eq!(result.dataframe.shape(), (1, 2));
    assert_eq!(result.detected_delimiter, Some(';'));
    assert_eq!(
        result
            .dataframe
            .column("note")
            .expect("note column")
            .str()
            .expect("note strings")
            .get(0),
        Some("safe"),
    );
}

#[test]
fn csv_auto_delimiter_skipped_multiline_record_remains_one_record() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        skip_rows: 1,
        quote_char: Some(b'\''),
        comment_char: Some(b'#'),
        ..Default::default()
    };
    let result = parse_file_content(ParseFileContentRequest {
        filename: "multiline-preamble.csv",
        content: "\u{feff}'report,a\r\n#quoted''stuff',a,b,c,d\r\nname\tnote\r\nZoë\t'safe|value'\r\n",
        csv_config: &config,
    })
    .expect("skip_rows must consume a complete quoted record with the configured quote policy");

    assert_eq!(result.dataframe.shape(), (1, 2));
    assert_eq!(result.detected_delimiter, Some('\t'));
    assert_eq!(
        result
            .dataframe
            .column("note")
            .expect("note column")
            .str()
            .expect("note strings")
            .get(0),
        Some("safe|value"),
    );
}

#[test]
fn csv_auto_delimiter_skipped_headerless_empty_record_is_counted() {
    let config = crate::services::operations::csv::options::ProcessingConfig {
        has_header: false,
        skip_rows: 1,
        ..Default::default()
    };
    let result = parse_file_content(ParseFileContentRequest {
        filename: "headerless.csv",
        content: "\nZoë;safe\n",
        csv_config: &config,
    })
    .expect("without a header, an initial empty record counts toward skip_rows");

    assert_eq!(result.dataframe.shape(), (1, 2));
    assert_eq!(result.detected_delimiter, Some(';'));
    for (column, expected) in result.dataframe.columns().iter().zip(["Zoë", "safe"]) {
        assert_eq!(
            column.str().expect("imported string column").get(0),
            Some(expected),
        );
    }
}

#[test]
fn csv_auto_delimiter_finishes_sampled_multiline_record() {
    const PAYLOAD_REPETITIONS: usize = 4;
    let payload = format!(
        "{}tail",
        "head\n# literal \"quoted\"\n\n".repeat(PAYLOAD_REPETITIONS)
    );
    let content = format!(
        "\"{}\";safe\ntail,a,b,c,d,e;later\n",
        payload.replace('"', "\"\"")
    );
    let config = crate::services::operations::csv::options::ProcessingConfig {
        has_header: false,
        comment_char: Some(b'#'),
        ..Default::default()
    };
    let result = parse_file_content(ParseFileContentRequest {
        filename: "multiline-sample.csv",
        content: &content,
        csv_config: &config,
    })
    .expect("delimiter sampling must finish its quoted record without sampling subsequent rows");

    assert_eq!(result.dataframe.shape(), (2, 2));
    assert_eq!(result.detected_delimiter, Some(';'));
    let first = result
        .dataframe
        .columns()
        .first()
        .expect("first column")
        .str()
        .expect("first-column strings");
    assert_eq!(first.get(0), Some(payload.as_str()));
    assert_eq!(first.get(1), Some("tail,a,b,c,d,e"));
    let second = result
        .dataframe
        .columns()
        .last()
        .expect("second column")
        .str()
        .expect("second-column strings");
    assert_eq!(second.get(0), Some("safe"));
    assert_eq!(second.get(1), Some("later"));
}

#[test]
fn csv_auto_delimiter_finishes_sampled_multiline_header() {
    const HEADER_LINES: usize = 12;
    let header = format!("{}label", "heading\n".repeat(HEADER_LINES));
    let content = format!("\"{header}\"|note\nZoë|safe\n");
    let config = crate::services::operations::csv::options::ProcessingConfig::default();
    let result = parse_file_content(ParseFileContentRequest {
        filename: "multiline-header.csv",
        content: &content,
        csv_config: &config,
    })
    .expect("a multiline header must expose its separators before sampling stops");

    assert_eq!(result.dataframe.shape(), (1, 2));
    assert_eq!(result.detected_delimiter, Some('|'));
    assert_eq!(
        result
            .dataframe
            .column(&header)
            .expect("complete multiline header")
            .str()
            .expect("first-column strings")
            .get(0),
        Some("Zoë"),
    );
    assert_eq!(
        result
            .dataframe
            .column("note")
            .expect("note column")
            .str()
            .expect("note strings")
            .get(0),
        Some("safe"),
    );
}
