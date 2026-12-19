use super::model::*;
use super::*;

const EXCEL_FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/simple.xlsx");
use std::future::Future;

fn test_waker() -> std::task::Waker {
    unsafe fn clone(_: *const ()) -> std::task::RawWaker {
        std::task::RawWaker::new(std::ptr::null(), &VTABLE)
    }
    unsafe fn wake(_: *const ()) {}
    unsafe fn wake_by_ref(_: *const ()) {}
    unsafe fn drop(_: *const ()) {}

    static VTABLE: std::task::RawWakerVTable =
        std::task::RawWakerVTable::new(clone, wake, wake_by_ref, drop);
    let raw = std::task::RawWaker::new(std::ptr::null(), &VTABLE);
    // SAFETY: the test waker never dereferences the null data pointer and
    // all vtable callbacks are no-ops suitable for polling futures that are
    // expected to complete immediately in these unit tests.
    unsafe { std::task::Waker::from_raw(raw) }
}

fn block_on_ready<F: Future>(future: F) -> F::Output {
    let waker = test_waker();
    let mut context = std::task::Context::from_waker(&waker);
    let mut pinned = Box::pin(future);
    match Future::poll(pinned.as_mut(), &mut context) {
        std::task::Poll::Ready(output) => output,
        std::task::Poll::Pending => panic!("format processing future should not suspend"),
    }
}

#[test]
fn handler_registry_covers_every_public_file_format() {
    for format in ALL_FILE_FORMATS {
        let handler = format.handler();
        assert_eq!(handler.format(), format);
        assert!(!handler.primary_extension().is_empty());
        assert!(!handler.extensions().is_empty());
        assert!(handler.extensions().contains(&handler.primary_extension()));
    }

    for handler in &super::handlers::TABULAR_FORMAT_HANDLERS {
        assert!(ALL_FILE_FORMATS.contains(&handler.format()));
    }
}

const EXPECTED_CAPABILITIES: [(FileFormat, &str, &str, bool, bool, bool);
    TABULAR_FORMAT_HANDLER_COUNT] = [
    (
        FileFormat::Csv,
        CSV_EXTENSION,
        CSV_MIME_TYPE,
        true,
        true,
        true,
    ),
    (
        FileFormat::Json,
        JSON_EXTENSION,
        JSON_MIME_TYPE,
        false,
        false,
        true,
    ),
    (
        FileFormat::Parquet,
        PARQUET_EXTENSION,
        PARQUET_MIME_TYPE,
        false,
        false,
        false,
    ),
    (
        FileFormat::Excel,
        EXCEL_EXTENSION,
        EXCEL_MIME_TYPE,
        false,
        true,
        false,
    ),
    (
        FileFormat::Xml,
        XML_EXTENSION,
        XML_MIME_TYPE,
        false,
        false,
        true,
    ),
    (
        FileFormat::Yaml,
        YAML_EXTENSION,
        YAML_MIME_TYPE,
        false,
        false,
        false,
    ),
    (
        FileFormat::Toml,
        TOML_EXTENSION,
        TOML_MIME_TYPE,
        false,
        false,
        false,
    ),
];

#[test]
fn handler_capabilities_preserve_existing_metadata() {
    for (
        format,
        extension,
        mime_type,
        supports_delimiter,
        supports_header_detection,
        supports_string_export,
    ) in EXPECTED_CAPABILITIES
    {
        assert_eq!(format.extension(), extension);
        assert_eq!(format.mime_type(), mime_type);
        assert_eq!(format.supports_delimiter(), supports_delimiter);
        assert_eq!(
            format.supports_header_detection(),
            supports_header_detection
        );
        assert_eq!(format.supports_string_export(), supports_string_export);
    }
}

#[test]
fn pure_format_detection_request_normalizes_extension() {
    let detection = detect_format_from_request(FormatDetectionRequest {
        filename: "CUSTOMERS.CSV",
    })
    .expect("CSV extension should be supported");

    assert_eq!(detection.format, FileFormat::Csv);
    assert_eq!(detection.normalized_extension, CSV_EXTENSION);
}

#[test]
fn json_document_and_record_extensions_detect_as_one_format() {
    for (filename, extension) in [
        ("rows.JSON", "json"),
        ("rows.JsOnL", "jsonl"),
        ("rows.NDJSON", "ndjson"),
    ] {
        let detection = detect_format_from_request(FormatDetectionRequest { filename })
            .expect("JSON document and record extensions should be recognized");
        assert_eq!(detection.format, FileFormat::Json);
        assert_eq!(detection.normalized_extension, extension);
    }
}

#[test]
fn pure_format_detection_request_rejects_unsupported_extension() {
    let error = detect_format_from_request(FormatDetectionRequest {
        filename: "notes.txt",
    })
    .expect_err("text files are not tabular Seaglass formats");

    assert!(matches!(error, FileFormatError::UnsupportedFormat(extension) if extension == "txt"));
}

#[test]
fn preserves_extensions_are_recognized_and_rejected_as_non_tabular() {
    for filename in ["catalog.pr", "receipt.PRB"] {
        let error = detect_format_from_request(FormatDetectionRequest { filename })
            .expect_err("Preserves must not enter arbitrary tabular I/O");
        assert!(matches!(
            error,
            FileFormatError::PreservesTabularDataIoUnsupported { .. }
        ));
        assert_eq!(
            error.to_string(),
            PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
        );
    }
}

#[test]
fn explicit_format_paths_still_reject_preserves_extensions() {
    assert!(ensure_tabular_path_supported("table.csv").is_ok());
    assert!(ensure_tabular_path_supported("directory/table").is_ok());
    let error = ensure_tabular_path_supported("table.pr")
        .expect_err("path gate must be independent of an explicit format selector");
    assert_eq!(
        error.to_string(),
        PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
    );
}

#[test]
fn pure_extension_detection_request_uses_explicit_fact() {
    let detection =
        detect_format_from_extension_request(ExtensionDetectionRequest { extension: "JSON" })
            .expect("JSON extension should be supported");

    assert_eq!(detection.format, FileFormat::Json);
    assert_eq!(detection.normalized_extension, JSON_EXTENSION);
}

#[test]
fn pure_extension_detection_request_rejects_dotted_fact() {
    let error = detect_format_from_extension_request(ExtensionDetectionRequest {
        extension: "archive.tar",
    })
    .expect_err("explicit extension facts must not contain path separators");

    assert!(
        matches!(error, FileFormatError::InvalidExtension(extension) if extension == "archive.tar")
    );
}

#[test]
fn pure_extension_detection_request_rejects_path_fact() {
    let error = detect_format_from_extension_request(ExtensionDetectionRequest {
        extension: "fixtures/csv",
    })
    .expect_err("explicit extension facts must not contain path separators");

    assert!(
        matches!(error, FileFormatError::InvalidExtension(extension) if extension == "fixtures/csv")
    );
}

#[test]
fn pure_extension_detection_request_rejects_missing_fact() {
    let error = detect_format_from_extension_request(ExtensionDetectionRequest { extension: " " })
        .expect_err("missing extension fact should fail closed");

    assert!(
        matches!(error, FileFormatError::InvalidExtension(extension) if extension == "empty extension")
    );
}

#[test]
fn legacy_extension_detection_delegates_with_compatible_error() {
    let format = FileFormat::from_extension("csv").expect("CSV extension should be supported");
    let error = FileFormat::from_extension("archive.tar")
        .expect_err("dotted extension facts should remain unsupported through facade");

    assert_eq!(format, FileFormat::Csv);
    assert!(
        matches!(error, FileFormatError::UnsupportedFormat(message) if message.contains("Unsupported file extension: archive.tar"))
    );
}

#[test]
fn legacy_filename_detection_delegates_to_pure_core() {
    let format = FileFormat::from_filename("orders.json").expect("JSON should be supported");

    assert_eq!(format, FileFormat::Json);
}

#[test]
fn legacy_filename_detection_preserves_unsupported_error() {
    let error = FileFormat::from_filename("notes.txt")
        .expect_err("unsupported extension should still fail");

    assert!(matches!(error, FileFormatError::UnsupportedFormat(extension) if extension == "txt"));
}

#[test]
fn unsupported_handlers_fail_closed_before_processing() {
    for format in [FileFormat::Yaml, FileFormat::Toml] {
        let error = format
            .handler()
            .process_bytes(b"name: Alice", format.extension(), None)
            .expect_err("unsupported handlers should fail closed");

        assert!(
            matches!(error, FileFormatError::ProcessingError(message) if message.contains(UNSUPPORTED_TABULAR_MATRIX_REASON))
        );
    }
}

#[test]
fn json_content_processor_loads_tabular_rows() {
    let dataframe = block_on_ready(FileFormatProcessor::process_content(FileContentRequest {
        content: r#"[{"name":"Alice","age":30},{"name":"Bob","age":25}]"#,
        filename: "rows.json",
        csv_delimiter: None,
    }))
    .expect("JSON content should import");

    assert_eq!(dataframe.height(), 2);
    assert_eq!(dataframe.width(), 2);
    assert!(dataframe.column("name").is_ok());
    assert!(dataframe.column("age").is_ok());
}

#[test]
fn malformed_json_content_processor_fails_closed() {
    let error = block_on_ready(FileFormatProcessor::process_content(FileContentRequest {
        content: "[{not valid json]",
        filename: "rows.json",
        csv_delimiter: None,
    }))
    .expect_err("invalid JSON should fail");

    assert!(matches!(error, FileFormatError::ProcessingError(message) if !message.is_empty()));
}

#[test]
fn generated_xml_content_processor_loads_tabular_rows() {
    let dataframe = block_on_ready(FileFormatProcessor::process_content(FileContentRequest {
            content: r#"<dataset><metadata><column_count>2</column_count><row_count>2</row_count></metadata><data><row><name>Alice</name><age>30</age></row><row><name>Bob</name><age null="true"/></row></data></dataset>"#,
            filename: "rows.xml",
            csv_delimiter: None,
        }))
        .expect("generated XML content should import");

    assert_eq!(dataframe.height(), 2);
    assert_eq!(dataframe.width(), 2);
    assert!(dataframe.column("name").is_ok());
    assert!(dataframe.column("age").is_ok());
}

#[test]
fn arbitrary_xml_content_processor_fails_closed() {
    let error = block_on_ready(FileFormatProcessor::process_content(FileContentRequest {
        content: "<root><item>Alice</item></root>",
        filename: "rows.xml",
        csv_delimiter: None,
    }))
    .expect_err("arbitrary XML should remain unsupported");

    assert!(
        matches!(error, FileFormatError::ProcessingError(message) if message.contains("only Seaglass-generated XML datasets"))
    );
}

#[test]
fn excel_bytes_processor_loads_native_xlsx_rows() {
    let dataframe = block_on_ready(FileFormatProcessor::process_bytes(
        EXCEL_FIXTURE,
        "rows.xlsx",
        None,
    ))
    .expect("native xlsx bytes should import through processor");

    assert_eq!(dataframe.height(), 1);
    assert_eq!(dataframe.width(), 2);
}

#[test]
fn excel_bytes_processor_reads_real_biff8_and_rejects_spoofed_extension() {
    let fixture = include_bytes!("../../../examples/file_example_XLS_50.xls");
    let frame = block_on_ready(FileFormatProcessor::process_bytes(fixture, "rows.xls", None))
        .expect("BIFF8 compound workbook should import");
    assert_eq!(frame.height(), 50);
    assert!(frame.width() > 1);

    let wrong_extension = block_on_ready(FileFormatProcessor::process_bytes(
        fixture, "rows.xlsx", None,
    ));
    assert!(wrong_extension.is_err(), "BIFF data must not masquerade as XLSX");
    let invalid = block_on_ready(FileFormatProcessor::process_bytes(
        b"legacy workbook placeholder", "rows.xls", None,
    ));
    assert!(invalid.is_err(), "invalid BIFF content must fail closed");
}

#[test]
fn yaml_toml_content_processor_reports_tabular_boundary() {
    for filename in ["rules.yaml", "config.toml"] {
        let error = block_on_ready(FileFormatProcessor::process_content(FileContentRequest {
            content: "name: Alice",
            filename,
            csv_delimiter: None,
        }))
        .expect_err("YAML/TOML content is not tabular file I/O");
        assert!(
            matches!(error, FileFormatError::ProcessingError(ref message) if message.contains("not part of the CSV/Parquet/Excel/JSON/generated XML tabular source/sink matrix")),
            "unexpected boundary error for {filename}: {error:?}"
        );
    }
}

#[test]
fn delimiter_names_and_symbols_parse_case_insensitively() {
    let cases = [
        ("comma", CsvDelimiter::Comma),
        ("COMMA", CsvDelimiter::Comma),
        (",", CsvDelimiter::Comma),
        ("Semicolon", CsvDelimiter::Semicolon),
        (";", CsvDelimiter::Semicolon),
        ("TAB", CsvDelimiter::Tab),
        ("\\t", CsvDelimiter::Tab),
        ("\t", CsvDelimiter::Tab),
        ("Pipe", CsvDelimiter::Pipe),
        ("|", CsvDelimiter::Pipe),
    ];
    for (text, expected) in cases {
        assert_eq!(CsvDelimiter::from_string(text), Ok(expected.clone()), "{text:?}");
        assert_eq!(CsvDelimiter::from_string_common(text), Ok(expected), "{text:?}");
    }
}

#[test]
fn custom_delimiters_keep_the_character_as_written() {
    // A literal character is data, not a name: `X` must not become `x`.
    for (text, byte) in [("X", b'X'), ("x", b'x'), ("@", b'@'), ("1", b'1'), (" ", b' ')] {
        let delimiter = CsvDelimiter::from_string(text)
            .unwrap_or_else(|error| panic!("{text:?} should parse: {error}"));
        assert_eq!(delimiter.as_byte(), byte, "{text:?}");
    }
}

#[test]
fn delimiters_that_cannot_separate_csv_fields_are_rejected() {
    // Quotes and line breaks break CSV framing; the delimiter must be one byte.
    for text in ["\"", "'", "\n", "\r", "", "||", "semi", "§"] {
        assert!(CsvDelimiter::from_string(text).is_err(), "{text:?} must be rejected");
        assert!(CsvDelimiter::from_string_common(text).is_err(), "{text:?} must be rejected");
    }
}

mod boundaries;
