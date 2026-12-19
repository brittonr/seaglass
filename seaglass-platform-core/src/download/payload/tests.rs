mod tests {
    use super::{
        CsvFormulaPolicy, DownloadPayloadContent, DownloadPayloadError, DownloadPayloadRequest,
        plan_download_payload, plan_serializable_json_download, serialize_csv_download,
    };
    use serde::Serialize;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const BYTE_FILE_NAME: &str = "bytes.bin";
    const BYTE_PAYLOAD: &[u8] = b"binary payload";
    const TEXT_FILE_NAME: &str = "notes.txt";
    const TEXT_PAYLOAD: &str = "download text";
    const CSV_FILE_NAME: &str = "download.csv";
    const CSV_HEADER_NAME: &str = "name";
    const CSV_HEADER_VALUE: &str = "value";
    const CSV_ROW_NAME: &str = "seaglass";
    const CSV_ROW_VALUE: &str = "42";
    const CSV_EXPECTED_CONTENT: &str = "name,value\r\nseaglass,42\r\n";
    const CSV_SPECIAL_EXPECTED_CONTENT: &str = "\"name,display\",formula\r\n\"sea\"\"glass\nrow\",\"'=HYPERLINK(\"\"http://example.invalid\"\")\"\r\n";
    const HTML_FILE_NAME: &str = "report.html";
    const JSON_FILE_NAME: &str = "report.json";
    const UNKNOWN_FILE_NAME: &str = "README";
    const PATH_SHAPED_FILE_NAME: &str = "nested/export.csv";
    const SANITIZED_PATH_SHAPED_FILE_NAME: &str = "nested_export.csv";
    const RESERVED_FILE_NAME: &str = "CON";
    const EXPLICIT_MIME_TYPE: &str = "text/plain";
    const HTML_MIME_TYPE: &str = "text/html";
    const JSON_MIME_TYPE: &str = "application/json";
    const DEFAULT_MIME_TYPE: &str = "application/octet-stream";
    const JSON_EXPECTED_CONTENT: &str = "{\n  \"name\": \"seaglass\"\n}";

    #[test]
    fn plan_bytes_payload_keeps_bytes_and_prefers_explicit_mime() -> TestResult {
        let plan = plan_download_payload(DownloadPayloadRequest {
            filename: BYTE_FILE_NAME,
            content: DownloadPayloadContent::Bytes(BYTE_PAYLOAD),
            explicit_mime_type: Some(EXPLICIT_MIME_TYPE),
        })?;

        assert_eq!(plan.safe_filename, BYTE_FILE_NAME);
        assert_eq!(plan.bytes, BYTE_PAYLOAD);
        assert_eq!(plan.mime_type, EXPLICIT_MIME_TYPE);
        assert_eq!(plan.csv_formula_policy, None);
        Ok(())
    }

    #[test]
    fn plan_text_payload_uses_filename_mime() -> TestResult {
        let plan = plan_download_payload(DownloadPayloadRequest {
            filename: TEXT_FILE_NAME,
            content: DownloadPayloadContent::Text(TEXT_PAYLOAD),
            explicit_mime_type: None,
        })?;

        assert_eq!(plan.bytes, TEXT_PAYLOAD.as_bytes());
        assert_eq!(plan.mime_type, EXPLICIT_MIME_TYPE);
        Ok(())
    }

    #[test]
    fn plan_payload_uses_filename_mime_when_explicit_mime_is_blank() -> TestResult {
        let plan = plan_download_payload(DownloadPayloadRequest {
            filename: HTML_FILE_NAME,
            content: DownloadPayloadContent::Text(TEXT_PAYLOAD),
            explicit_mime_type: Some(""),
        })?;

        assert_eq!(plan.mime_type, HTML_MIME_TYPE);
        Ok(())
    }

    #[test]
    fn plan_payload_defaults_unknown_filename_mime() -> TestResult {
        let plan = plan_download_payload(DownloadPayloadRequest {
            filename: UNKNOWN_FILE_NAME,
            content: DownloadPayloadContent::Text(TEXT_PAYLOAD),
            explicit_mime_type: None,
        })?;

        assert_eq!(plan.mime_type, DEFAULT_MIME_TYPE);
        Ok(())
    }

    #[test]
    fn plan_csv_payload_serializes_rows_with_crlf() -> TestResult {
        let headers = vec![CSV_HEADER_NAME.to_string(), CSV_HEADER_VALUE.to_string()];
        let rows = vec![vec![CSV_ROW_NAME.to_string(), CSV_ROW_VALUE.to_string()]];

        let plan = plan_download_payload(DownloadPayloadRequest {
            filename: CSV_FILE_NAME,
            content: DownloadPayloadContent::Csv {
                headers: &headers,
                rows: &rows,
            },
            explicit_mime_type: None,
        })?;

        assert_eq!(plan.bytes, CSV_EXPECTED_CONTENT.as_bytes());
        assert_eq!(plan.mime_type, "text/csv");
        assert_eq!(plan.csv_formula_policy, Some(CsvFormulaPolicy::Escape));
        Ok(())
    }

    #[test]
    fn serialize_csv_download_quotes_special_cells_and_hardens_formulas() -> TestResult {
        let headers = vec!["name,display".to_string(), "formula".to_string()];
        let rows = vec![vec![
            "sea\"glass\nrow".to_string(),
            "=HYPERLINK(\"http://example.invalid\")".to_string(),
        ]];

        let csv = serialize_csv_download(&headers, &rows)?;

        assert_eq!(csv.csv_formula_policy, Some(CsvFormulaPolicy::Escape));
        assert_eq!(csv.content, CSV_SPECIAL_EXPECTED_CONTENT);
        Ok(())
    }

    #[test]
    fn csv_download_rejects_escaped_header_collision_without_exposing_name() {
        let headers = ["=secret".to_string(), "'=secret".to_string()];
        let error = serialize_csv_download(&headers, &[]).expect_err("collision must reject");
        let message = error.to_string();
        assert!(message.contains("column index 1"), "{message}");
        assert!(!message.contains("secret"), "{message}");
    }

    #[test]
    fn csv_download_hardens_control_prefixed_quoted_formulas() -> TestResult {
        let headers = vec!["formula".to_string(), "other".to_string()];
        let rows = vec![vec![
            "\r\t=HYPERLINK(\"https://example.invalid\",\"click\")".to_string(),
            "benign".to_string(),
        ]];

        let csv = serialize_csv_download(&headers, &rows)?;
        assert_eq!(
            csv.content,
            "formula,other\r\n\"'\r\t=HYPERLINK(\"\"https://example.invalid\"\",\"\"click\"\")\",benign\r\n"
        );
        Ok(())
    }

    #[test]
    fn plan_json_value_payload_uses_pretty_json_and_filename_mime() -> TestResult {
        let value = serde_json::json!({ "name": "seaglass" });

        let plan = plan_download_payload(DownloadPayloadRequest {
            filename: JSON_FILE_NAME,
            content: DownloadPayloadContent::JsonValue(&value),
            explicit_mime_type: None,
        })?;
        let json = std::str::from_utf8(&plan.bytes)?;

        assert_eq!(json, JSON_EXPECTED_CONTENT);
        assert_eq!(plan.mime_type, JSON_MIME_TYPE);
        assert_eq!(plan.csv_formula_policy, None);
        Ok(())
    }

    #[test]
    fn plan_payload_sanitizes_path_shaped_filename() -> TestResult {
        let plan = plan_download_payload(DownloadPayloadRequest {
            filename: PATH_SHAPED_FILE_NAME,
            content: DownloadPayloadContent::Bytes(BYTE_PAYLOAD),
            explicit_mime_type: None,
        })?;

        assert_eq!(plan.safe_filename, SANITIZED_PATH_SHAPED_FILE_NAME);
        Ok(())
    }

    #[test]
    fn serialize_csv_download_rejects_row_width_mismatch() {
        let error = serialize_csv_download(
            &[CSV_HEADER_NAME.to_string(), CSV_HEADER_VALUE.to_string()],
            &[vec![CSV_ROW_NAME.to_string()]],
        )
        .expect_err("row width mismatch should fail");

        assert!(matches!(
            error,
            DownloadPayloadError::Serialization(message)
                if message.contains("1 cells") && message.contains("2 columns")
        ));
    }

    #[test]
    fn plan_serializable_json_download_reports_serialization_failure() {
        let error = plan_serializable_json_download(JSON_FILE_NAME, &FailingSerialize, None)
            .expect_err("serialization must fail before adapter effects");

        assert!(matches!(
            error,
            DownloadPayloadError::Serialization(message)
                if message.contains("download serialization failed")
        ));
    }

    #[test]
    fn plan_payload_rejects_empty_filename() {
        let error = plan_download_payload(DownloadPayloadRequest {
            filename: " ",
            content: DownloadPayloadContent::Bytes(BYTE_PAYLOAD),
            explicit_mime_type: None,
        })
        .expect_err("empty filename should fail");

        assert_filename_error_contains(error, "empty");
    }

    #[test]
    fn plan_payload_rejects_reserved_filename() {
        let error = plan_download_payload(DownloadPayloadRequest {
            filename: RESERVED_FILE_NAME,
            content: DownloadPayloadContent::Bytes(BYTE_PAYLOAD),
            explicit_mime_type: None,
        })
        .expect_err("reserved filename should fail");

        assert_filename_error_contains(error, "reserved");
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "the test helper must classify every download payload error variant"
        )
    )]
    fn assert_filename_error_contains(error: DownloadPayloadError, needle: &str) {
        let message = match error {
            DownloadPayloadError::Filename(message) => message,
            DownloadPayloadError::Serialization(message) => {
                assert!(false, "expected filename error, got {message}");
                message
            }
        };
        assert!(message.contains(needle), "message was {message:?}");
    }

    struct FailingSerialize;

    impl Serialize for FailingSerialize {
        fn serialize<S>(&self, _serializer: S) -> Result<S::Ok, S::Error>
        where
            S: serde::Serializer,
        {
            Err(serde::ser::Error::custom("download serialization failed"))
        }
    }
}
