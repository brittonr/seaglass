use super::*;

#[test]
fn worksheet_names_follow_excel_rules() {
    assert!(validate_worksheet_name("Report").is_ok());
    assert!(validate_worksheet_name(&"x".repeat(31)).is_ok());
    for invalid in [
        "",
        "x".repeat(32).as_str(),
        "bad[name]",
        "a:b",
        "a*b",
        "a?b",
        "a/b",
        "a\\b",
    ] {
        assert!(
            validate_worksheet_name(invalid).is_err(),
            "{invalid:?} should be refused"
        );
    }
}

use std::future::Future;
use std::io::Write;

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
        std::task::Poll::Pending => panic!("export future should not suspend"),
    }
}

#[test]
fn download_request_accepts_named_content() {
    let request = DownloadRequest::new(DownloadRequestInput {
        filename: "result.csv",
        content: "name,count\nalice,1",
    })
    .expect("download request should be valid");

    assert_eq!(request.filename, "result.csv");
    assert!(request.content.contains("alice"));
}

#[test]
fn download_request_rejects_missing_shell_facts() {
    let empty_filename = DownloadRequest::new(DownloadRequestInput {
        filename: " ",
        content: "content",
    })
    .unwrap_err();
    let empty_content = DownloadRequest::new(DownloadRequestInput {
        filename: "result.csv",
        content: "",
    })
    .unwrap_err();

    assert_eq!(empty_filename, DownloadRequestError::EmptyFilename);
    assert_eq!(empty_content, DownloadRequestError::EmptyContent);
}

#[test]
fn temporary_export_path_stays_beside_target() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("result.csv");

    let temp_path = atomic::temporary_path(&target).expect("temp path should be valid");

    assert_eq!(temp_path.parent(), Some(directory.path()));
    let temp_name = temp_path
        .file_name()
        .and_then(|name| name.to_str())
        .expect("temp path should have utf-8 name");
    assert!(temp_name.starts_with(".result.csv."));
    assert!(temp_name.ends_with(".tmp"));
}

#[test]
fn failed_atomic_export_keeps_existing_file_and_removes_temp() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("result.csv");
    std::fs::write(&target, "previous").expect("previous file should write");

    let result = atomic::file(target.to_str().expect("target should be utf-8"), |file| {
        file.write_all(b"partial")
            .map_err(|error| FileExportError::FileWrite(error.to_string()))?;
        Err(FileExportError::Export("simulated failure".to_string()))
    });

    assert!(matches!(result, Err(FileExportError::Export(_))));
    assert_eq!(
        std::fs::read_to_string(&target).expect("previous file should remain"),
        "previous"
    );
    let temp_entries = std::fs::read_dir(directory.path())
        .expect("directory should be readable")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(temp_entries, 0);
}

#[test]
fn csv_export_replaces_existing_file_after_success() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("result.csv");
    std::fs::write(&target, "previous").expect("previous file should write");
    let dataframe =
        df!("name" => ["alice"], "count" => [1i32]).expect("dataframe should be created");
    let service = FileExportService::new();

    block_on_ready(service.export_dataframe(
        &dataframe,
        target.to_str().expect("target should be utf-8"),
        super::super::FileFormat::Csv,
    ))
    .expect("csv export should succeed");

    let written = std::fs::read_to_string(&target).expect("export should write target");
    assert!(written.contains("name,count"));
    assert!(written.contains("alice,1"));
}

#[test]
fn csv_file_and_string_exports_escape_decoded_formulas_without_changing_other_cells() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("formula.csv");
    let dataframe = df!(
        "text" => ["\t=HYPERLINK(\"https://example.invalid\",\"click\")", "benign"],
        "number" => [-7_i32, 3_i32]
    )
    .expect("dataframe should be created");
    let service = FileExportService::new();
    let format = super::super::FileFormat::Csv;
    let string = service
        .export_to_string(&dataframe, format)
        .expect("string export should succeed");
    let file_export = block_on_ready(service.export_dataframe(
        &dataframe,
        target.to_str().expect("target should be utf-8"),
        format,
    ))
    .expect("file export should succeed");
    assert_eq!(
        string.csv_formula_policy,
        Some(seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape)
    );
    assert_eq!(file_export.csv_formula_policy, string.csv_formula_policy);
    let bytes = std::fs::read(&target).expect("CSV file should be readable");
    let decoded_string = CsvReader::new(std::io::Cursor::new(string.content.as_bytes()))
        .finish()
        .expect("CSV string should decode");
    let decoded_file = CsvReader::new(std::io::Cursor::new(bytes))
        .finish()
        .expect("CSV file should decode");
    for decoded in [&decoded_string, &decoded_file] {
        let text = decoded
            .column("text")
            .expect("text column")
            .str()
            .expect("text values");
        assert_eq!(
            text.get(0),
            Some("'\t=HYPERLINK(\"https://example.invalid\",\"click\")")
        );
        assert_eq!(text.get(1), Some("benign"));
        let numbers = decoded
            .column("number")
            .expect("number column")
            .i64()
            .expect("integer values");
        assert_eq!(numbers.get(0), Some(-7));
        assert_eq!(numbers.get(1), Some(3));
    }
    assert_eq!(
        dataframe
            .column("text")
            .expect("source column")
            .str()
            .expect("source values")
            .get(0),
        Some("\t=HYPERLINK(\"https://example.invalid\",\"click\")")
    );
}

#[test]
fn csv_explicit_preserve_and_reject_apply_to_file_and_string_exports() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("formula.csv");
    let dataframe = df!("text" => ["=HYPERLINK(\"https://example.invalid\",\"click\")"])
        .expect("dataframe should be created");
    let service = FileExportService::new();
    let format = super::super::FileFormat::Csv;
    let preserve = ExportOptions {
        csv_formula_policy: seaglass_platform_core::download::payload::CsvFormulaPolicy::Preserve,
        ..ExportOptions::default()
    };
    let raw = service
        .export_to_string_with_options(&dataframe, format, &preserve)
        .expect("preserve string export should succeed");
    let file_export = block_on_ready(service.export_dataframe_with_options(
        &dataframe,
        target.to_str().expect("target should be utf-8"),
        format,
        &preserve,
    ))
    .expect("preserve file export should succeed");
    assert_eq!(
        raw.csv_formula_policy,
        Some(seaglass_platform_core::download::payload::CsvFormulaPolicy::Preserve)
    );
    assert_eq!(file_export.csv_formula_policy, raw.csv_formula_policy);
    assert_eq!(
        std::fs::read(&target).expect("file should be readable"),
        raw.content.as_bytes()
    );
    let decoded = CsvReader::new(std::io::Cursor::new(raw.content.into_bytes()))
        .finish()
        .expect("CSV should decode");
    assert_eq!(
        decoded
            .column("text")
            .expect("text column")
            .str()
            .expect("text values")
            .get(0),
        Some("=HYPERLINK(\"https://example.invalid\",\"click\")")
    );

    let reject = ExportOptions {
        csv_formula_policy: seaglass_platform_core::download::payload::CsvFormulaPolicy::Reject,
        ..ExportOptions::default()
    };
    let original = std::fs::read(&target).expect("existing file should be readable");
    let string_error = service
        .export_to_string_with_options(&dataframe, format, &reject)
        .expect_err("reject string export must fail");
    let file_error = block_on_ready(service.export_dataframe_with_options(
        &dataframe,
        target.to_str().expect("target should be utf-8"),
        format,
        &reject,
    ))
    .expect_err("reject file export must fail");
    for error in [string_error, file_error] {
        let message = error.to_string();
        assert!(message.contains("row 0"));
        assert!(message.contains("text"));
        assert!(!message.contains("HYPERLINK"));
    }
    assert_eq!(
        std::fs::read(&target).expect("existing file should survive"),
        original
    );
    let temp_entries = std::fs::read_dir(directory.path())
        .expect("directory should be readable")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(temp_entries, 0);

    let benign = df!("text" => ["plain"]).expect("benign dataframe");
    let rejected_string = service
        .export_to_string_with_options(&benign, format, &reject)
        .expect("Reject policy accepts benign strings");
    let rejected_file = block_on_ready(service.export_dataframe_with_options(
        &benign,
        target.to_str().expect("target should be utf-8"),
        format,
        &reject,
    ))
    .expect("Reject policy accepts benign file export");
    assert_eq!(
        rejected_string.csv_formula_policy,
        Some(seaglass_platform_core::download::payload::CsvFormulaPolicy::Reject)
    );
    assert_eq!(
        rejected_file.csv_formula_policy,
        rejected_string.csv_formula_policy
    );
}

#[test]
fn csv_header_policy_respects_include_header_before_file_publication() {
    use seaglass_platform_core::download::payload::CsvFormulaPolicy;

    let directory = tempfile::tempdir().expect("directory");
    let target = directory.path().join("headers.csv");
    std::fs::write(&target, b"existing").expect("seed target");
    let source = df!("=hostile" => ["safe"], "'=hostile" => ["ok"]).expect("source");
    let service = FileExportService::new();
    let format = super::super::FileFormat::Csv;
    let with_header = ExportOptions::default();
    let error = service
        .export_to_string_with_options(&source, format, &with_header)
        .expect_err("collision must fail");
    assert!(error.to_string().contains("collision"));
    let error = block_on_ready(service.export_dataframe_with_options(
        &source,
        target.to_str().expect("path"),
        format,
        &with_header,
    ))
    .expect_err("colliding headers must fail before publication");
    assert!(error.to_string().contains("collision"));
    assert_eq!(std::fs::read(&target).expect("target"), b"existing");

    let reject = ExportOptions {
        csv_formula_policy: CsvFormulaPolicy::Reject,
        ..ExportOptions::default()
    };
    let error = block_on_ready(service.export_dataframe_with_options(
        &source,
        target.to_str().expect("path"),
        format,
        &reject,
    ))
    .expect_err("hostile header must reject before file publication");
    assert!(error.to_string().contains("column index 0"));
    assert!(!error.to_string().contains("hostile"));
    assert_eq!(std::fs::read(&target).expect("target"), b"existing");

    let preserve = ExportOptions {
        csv_formula_policy: CsvFormulaPolicy::Preserve,
        ..ExportOptions::default()
    };
    let raw = service
        .export_to_string_with_options(&source, format, &preserve)
        .expect("preserve");
    let decoded = CsvReader::new(std::io::Cursor::new(raw.content.as_bytes()))
        .finish()
        .expect("preserved CSV should decode");
    assert_eq!(
        decoded
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["=hostile", "'=hostile"]
    );

    for policy in [CsvFormulaPolicy::Escape, CsvFormulaPolicy::Reject] {
        let headerless = ExportOptions {
            csv_formula_policy: policy,
            include_header: false,
            ..ExportOptions::default()
        };
        let text = service
            .export_to_string_with_options(&source, format, &headerless)
            .expect("headerless string export");
        block_on_ready(service.export_dataframe_with_options(
            &source,
            target.to_str().expect("path"),
            format,
            &headerless,
        ))
        .expect("headerless file export");
        let file_bytes = std::fs::read(&target).expect("target");
        for bytes in [text.content.as_bytes(), file_bytes.as_slice()] {
            let decoded = polars_io::csv::read::CsvReadOptions::default()
                .with_has_header(false)
                .into_reader_with_file_handle(std::io::Cursor::new(bytes))
                .finish()
                .expect("headerless CSV should decode");
            assert_eq!(decoded.shape(), (1, 2));
            assert_eq!(
                decoded.columns()[0].str().expect("text").get(0),
                Some("safe")
            );
            assert_eq!(
                decoded.columns()[1].str().expect("text").get(0),
                Some("ok")
            );
        }
    }
    assert_eq!(
        source
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["=hostile", "'=hostile"]
    );
}

#[test]
fn json_export_writes_array_document_readable_by_service_parser() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("result.json");
    let dataframe = df!("name" => ["alice", "bob"], "count" => [1i64, 2i64])
        .expect("dataframe should be created");
    let service = FileExportService::new();

    let file_export = block_on_ready(service.export_dataframe(
        &dataframe,
        target.to_str().expect("target should be utf-8"),
        super::super::FileFormat::Json,
    ))
    .expect("json export should succeed");
    assert_eq!(file_export.csv_formula_policy, None);
    let string_export = service
        .export_to_string(&dataframe, super::super::FileFormat::Json)
        .expect("JSON string export should succeed");
    assert_eq!(string_export.csv_formula_policy, None);

    let bytes = std::fs::read(&target).expect("json should be written");
    for content in [bytes.as_slice(), string_export.content.as_bytes()] {
        let rows: serde_json::Value =
            serde_json::from_slice(content).expect("export should be a JSON document");
        assert_eq!(
            rows,
            serde_json::json!([
                {"name": "alice", "count": 1},
                {"name": "bob", "count": 2}
            ])
        );
        let round_tripped = crate::json::read_json_to_dataframe(content)
            .expect("service JSON export should import through parser");
        assert_eq!(
            round_tripped.column("name").unwrap().str().unwrap().get(0),
            Some("alice")
        );
        assert_eq!(
            round_tripped.column("count").unwrap().i64().unwrap().get(1),
            Some(2)
        );
    }
}

#[test]
fn empty_json_export_is_an_array_document() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("empty.json");
    let dataframe = DataFrame::new(0, vec![Series::new("name".into(), Vec::<&str>::new()).into()])
        .expect("empty dataframe should be created");
    let service = FileExportService::new();

    block_on_ready(service.export_dataframe(
        &dataframe,
        target.to_str().expect("target should be utf-8"),
        super::super::FileFormat::Json,
    ))
    .expect("empty json file should export");
    let file = std::fs::read(&target).expect("empty json file should be readable");
    let string = service
        .export_to_string(&dataframe, super::super::FileFormat::Json)
        .expect("empty JSON string should export");
    for content in [file.as_slice(), string.content.as_bytes()] {
        let rows: serde_json::Value =
            serde_json::from_slice(content).expect("empty output should be valid JSON");
        assert_eq!(rows, serde_json::json!([]));
    }
}

#[test]
fn explicit_json_line_extensions_export_records() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let dataframe = df!("name" => ["alice", "bob"], "count" => [1i64, 2i64])
        .expect("dataframe should be created");
    let service = FileExportService::new();

    for filename in ["result.jsonl", "result.NDJSON"] {
        let target = directory.path().join(filename);
        block_on_ready(service.export_dataframe(
            &dataframe,
            target.to_str().expect("target should be utf-8"),
            super::super::FileFormat::Json,
        ))
        .expect("explicit JSON-lines path should export");

        let bytes = std::fs::read(&target).expect("JSON records should be readable");
        let records = bytes
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice::<serde_json::Value>(line).expect("valid JSON row"))
            .collect::<Vec<_>>();
        assert_eq!(
            records,
            vec![
                serde_json::json!({"name": "alice", "count": 1}),
                serde_json::json!({"name": "bob", "count": 2})
            ]
        );
        let round_tripped = crate::json::read_json_to_dataframe(&bytes)
            .expect("service should read explicitly line-delimited JSON");
        assert_eq!(
            round_tripped.column("name").unwrap().str().unwrap().get(1),
            Some("bob")
        );
        assert_eq!(
            round_tripped.column("count").unwrap().i64().unwrap().get(0),
            Some(1)
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn parquet_export_writes_round_trippable_table() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("result.parquet");
    let dataframe = df!("name" => ["alice", "bob"], "count" => [1i64, 2i64])
        .expect("dataframe should be created");
    let service = FileExportService::new();

    block_on_ready(service.export_dataframe(
        &dataframe,
        target.to_str().expect("target should be utf-8"),
        super::super::FileFormat::Parquet,
    ))
    .expect("parquet export should succeed");

    let file = std::fs::File::open(&target).expect("parquet should be readable");
    let round_tripped = ParquetReader::new(file)
        .finish()
        .expect("parquet output should parse");
    assert_eq!(round_tripped.height(), dataframe.height());
    assert_eq!(round_tripped.width(), dataframe.width());
}

#[test]
fn preserves_exports_reject_before_create_or_truncate_even_with_explicit_csv_format() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let absent_target = directory.path().join("absent.pr");
    let existing_target = directory.path().join("existing.prb");
    std::fs::write(&existing_target, "preserve-me").expect("existing target should write");
    let dataframe = df!("name" => ["alice"]).expect("dataframe should be created");
    let service = FileExportService::new();

    for target in [&absent_target, &existing_target] {
        let result = block_on_ready(service.export_dataframe(
            &dataframe,
            target.to_str().expect("target should be utf-8"),
            super::super::FileFormat::Csv,
        ));
        assert!(matches!(
            result,
            Err(FileExportError::UnsupportedFormat(ref message))
                if message == crate::formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
        ));
    }

    assert!(!absent_target.exists(), "rejected sink must not be created");
    assert_eq!(
        std::fs::read_to_string(&existing_target).expect("existing target should remain"),
        "preserve-me"
    );
    let temp_entries = std::fs::read_dir(directory.path())
        .expect("directory should be readable")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(temp_entries, 0);
}

#[test]
fn yaml_and_toml_exports_reject_before_target_side_effects() {
    for (format, file_name) in [
        (super::super::FileFormat::Yaml, "result.yaml"),
        (super::super::FileFormat::Toml, "result.toml"),
    ] {
        let directory = tempfile::tempdir().expect("tempdir should be created");
        let target = directory.path().join(file_name);
        let dataframe = df!("name" => ["alice"]).expect("dataframe should be created");
        let service = FileExportService::new();

        let result = block_on_ready(service.export_dataframe(
            &dataframe,
            target.to_str().expect("target should be utf-8"),
            format,
        ));

        assert!(
            matches!(result, Err(FileExportError::UnsupportedFormat(message)) if !message.is_empty())
        );
        assert!(!target.exists());
        let temp_entries = std::fs::read_dir(directory.path())
            .expect("directory should be readable")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(temp_entries, 0);
    }
}

#[test]
fn supported_formats_only_lists_executable_path_exports() {
    let service = FileExportService::new();

    #[cfg(not(target_arch = "wasm32"))]
    assert_eq!(
        service.supported_formats(),
        vec![
            super::super::FileFormat::Csv,
            super::super::FileFormat::Json,
            super::super::FileFormat::Parquet,
            super::super::FileFormat::Excel,
            super::super::FileFormat::Xml,
        ]
    );

    #[cfg(target_arch = "wasm32")]
    assert_eq!(
        service.supported_formats(),
        Vec::<super::super::FileFormat>::new()
    );
}

#[test]
fn generated_xml_export_writes_round_trippable_dataset() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("result.xml");
    let dataframe = df!("name" => ["alice", "bob"], "count" => ["1", "2"])
        .expect("dataframe")
        .head(Some(0));
    let service = FileExportService::new();

    block_on_ready(service.export_dataframe(
        &dataframe,
        target.to_str().expect("target should be utf-8"),
        super::super::FileFormat::Xml,
    ))
    .expect("generated XML export should succeed");

    let written = std::fs::read_to_string(&target).expect("xml should be written");
    let round_tripped = crate::markup::read_generated_xml_to_dataframe(&written)
        .expect("service XML export should import through generated XML parser");
    assert_eq!(round_tripped.height(), 0);
    assert_eq!(round_tripped.schema(), dataframe.schema());
}

#[test]
fn generated_xml_export_rejects_invalid_column_names_before_target_side_effects() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("result.xml");
    let dataframe = df!("not a tag" => ["alice"]).expect("dataframe");
    let service = FileExportService::new();

    let result = block_on_ready(service.export_dataframe(
        &dataframe,
        target.to_str().expect("target should be utf-8"),
        super::super::FileFormat::Xml,
    ));

    assert!(
        matches!(result, Err(FileExportError::Export(message)) if message.contains("column names"))
    );
    assert!(!target.exists());
    let temp_entries = std::fs::read_dir(directory.path())
        .expect("directory should be readable")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(temp_entries, 0);
}

#[test]
fn generated_xml_rejects_forbidden_text_before_target_side_effects() {
    let dataframe = df!("value" => ["valid first row", "invalid\0last row"])
        .expect("dataframe should build");
    let service = FileExportService::new();

    for original in [None, Some("previous export")] {
        let directory = tempfile::tempdir().expect("tempdir should be created");
        let target = directory.path().join("result.xml");
        if let Some(content) = original {
            std::fs::write(&target, content).expect("existing target should be created");
        }

        let result = block_on_ready(service.export_dataframe(
            &dataframe,
            target.to_str().expect("target should be utf-8"),
            super::super::FileFormat::Xml,
        ));

        assert!(matches!(result, Err(FileExportError::Export(_))));
        if let Some(content) = original {
            assert_eq!(
                std::fs::read_to_string(&target).expect("target should remain"),
                content
            );
        } else {
            assert!(!target.exists());
        }
        let entries = std::fs::read_dir(directory.path())
            .expect("directory should remain readable")
            .count();
        assert_eq!(entries, usize::from(original.is_some()));
    }
}

#[test]
fn native_excel_preserves_owned_string_cells() {
    use calamine::Reader;

    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("result.xlsx");
    let mut dataframe = df! {
        "name" => ["row one", "row two"],
        "count" => [1_i32, 2],
    }
    .unwrap();
    let owned = "  owned <&\"' Ω  ";
    for (name, value) in [("owned", owned), ("empty", ""), ("formula_text", "=SUM(1,2)")] {
        dataframe
            .with_column(Column::new_scalar(
                name.into(),
                Scalar::new(DataType::String, AnyValue::StringOwned(value.into())),
                dataframe.height(),
            ))
            .unwrap();
    }
    block_on_ready(FileExportService::new().export_dataframe(
        &dataframe,
        target.to_str().unwrap(),
        super::super::FileFormat::Excel,
    ))
    .expect("native XLSX export");

    let mut workbook = calamine::open_workbook_auto(&target).expect("XLSX consumer");
    let rows = workbook
        .worksheet_range("Sheet1")
        .expect("worksheet")
        .rows()
        .map(|row| row.iter().map(ToString::to_string).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    assert_eq!(
        rows,
        [
            ["name", "count", "owned", "empty", "formula_text"].map(str::to_string).to_vec(),
            ["row one", "1", owned, "", "=SUM(1,2)"].map(str::to_string).to_vec(),
            ["row two", "2", owned, "", "=SUM(1,2)"].map(str::to_string).to_vec(),
        ]
    );
}

#[test]
fn native_excel_stores_dates_as_typed_cells() {
    use calamine::{Data, Reader};

    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("dates.xlsx");
    let days = Series::new("day".into(), [Some(19_727_i32), None])
        .cast(&DataType::Date)
        .unwrap();
    let instants = Series::new("at".into(), [Some(1_704_450_600_000_000_i64), None])
        .cast(&DataType::Datetime(TimeUnit::Microseconds, None))
        .unwrap();
    let dataframe = DataFrame::new(2, vec![days.into(), instants.into()]).unwrap();
    block_on_ready(FileExportService::new().export_dataframe(
        &dataframe,
        target.to_str().unwrap(),
        super::super::FileFormat::Excel,
    ))
    .expect("native XLSX export");

    let mut workbook = calamine::open_workbook_auto(&target).expect("XLSX consumer");
    let range = workbook.worksheet_range("Sheet1").expect("worksheet");
    assert!(matches!(range.get((1, 0)), Some(Data::DateTime(value)) if value.as_f64() == 45_296.0));
    assert!(
        matches!(range.get((1, 1)), Some(Data::DateTime(value)) if value.as_f64() == 45_296.0 + 0.4375)
    );
    assert_eq!(range.get((2, 0)), None, "a missing date writes no cell");
}

#[test]
fn xlsx_export_rejects_precision_loss_without_replacing_existing_file() {
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("result.xlsx");
    std::fs::write(&target, b"original").unwrap();
    let dataframe = df!("id" => [9_007_199_254_740_992_i64]).unwrap();
    let failure = block_on_ready(FileExportService::new().export_dataframe(
        &dataframe,
        target.to_str().unwrap(),
        super::super::FileFormat::Excel,
    ))
    .expect_err("XLSX cannot represent the id exactly");
    let message = failure.to_string();
    assert!(message.contains("exactly"), "{message}");
    assert!(message.contains("column 'id'"), "{message}");
    assert_eq!(std::fs::read(&target).unwrap(), b"original");
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn biff8_excel_round_trips_scalars_dates_null_and_formula_text() {
    use calamine::{Data, DataType as _, Reader, Xls};

    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("result.xls");
    let day = Series::new("day".into(), [Some(0_i32), None])
        .cast(&DataType::Date)
        .unwrap();
    let dataframe = DataFrame::new(
        2,
        vec![
            Series::new("name".into(), ["alice", "=1+1"]).into(),
            Series::new("count".into(), [1_i32, 2]).into(),
            Series::new("flag".into(), [true, false]).into(),
            day.into(),
            Series::new("optional".into(), [None::<i32>, Some(7)]).into(),
            Series::new(
                "exact".into(),
                [9_007_199_254_740_991_i64, -9_007_199_254_740_991],
            )
            .into(),
        ],
    )
    .unwrap();
    block_on_ready(FileExportService::new().export_dataframe(
        &dataframe,
        target.to_str().unwrap(),
        super::super::FileFormat::Excel,
    ))
    .unwrap();

    let bytes = std::fs::read(&target).unwrap();
    assert!(bytes.starts_with(&crate::spreadsheet::XLS_COMPOUND_FILE_SIGNATURE));
    let mut workbook = Xls::new(std::io::Cursor::new(bytes)).unwrap();
    let range = workbook.worksheet_range("Data").unwrap();
    assert_eq!(range.get((0, 0)), Some(&Data::String("name".to_string())));
    assert_eq!(range.get((1, 0)), Some(&Data::String("alice".to_string())));
    assert_eq!(range.get((1, 1)).and_then(|cell| cell.as_f64()), Some(1.0));
    assert_eq!(range.get((1, 2)), Some(&Data::Bool(true)));
    assert!(matches!(range.get((1, 3)), Some(Data::DateTime(value)) if value.as_f64() == 25_569.0));
    assert_eq!(range.get((1, 4)), Some(&Data::Empty));
    assert_eq!(range.get((2, 0)), Some(&Data::String("'=1+1".to_string())));
    assert_eq!(range.get((2, 4)).and_then(|cell| cell.as_f64()), Some(7.0));
    assert_eq!(
        range.get((1, 5)).and_then(|cell| cell.as_f64()),
        Some(9_007_199_254_740_991.0)
    );
    assert_eq!(
        range.get((2, 5)).and_then(|cell| cell.as_f64()),
        Some(-9_007_199_254_740_991.0)
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn biff8_sheet_name_defaults_to_data_and_honours_a_configured_name() {
    use calamine::{Data, DataType as _, Reader, Xls};

    let dataframe = DataFrame::new(2, vec![Series::new("id".into(), [1_i32, 2]).into()]).unwrap();
    for (sheet_name, expected) in [(None, "Data"), (Some("Report"), "Report")] {
        let bytes = encode_biff8_dataframe(&dataframe, sheet_name).unwrap();
        let mut workbook = Xls::new(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(workbook.sheet_names(), vec![expected.to_string()]);
        let range = workbook.worksheet_range(expected).unwrap();
        assert_eq!(range.get((0, 0)), Some(&Data::String("id".to_string())));
        assert_eq!(range.get((1, 0)).and_then(|cell| cell.as_f64()), Some(1.0));
    }

    // An empty name means the default, and an invalid name is refused before encoding.
    let bytes = encode_biff8_dataframe(&dataframe, Some("")).unwrap();
    let workbook = Xls::new(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(workbook.sheet_names(), vec!["Data".to_string()]);
    let error = encode_biff8_dataframe(&dataframe, Some("bad[name]")).unwrap_err();
    assert!(error.to_string().contains("worksheet name"), "{error}");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn biff8_dates_straddle_the_1900_leap_day_gap() {
    use calamine::{Data, Reader, Xls};

    // Polars dates are Unix days: 1900-01-01, 1900-02-28, 1900-03-01.
    let days = Series::new("day".into(), [-25_567_i32, -25_509, -25_508])
        .cast(&DataType::Date)
        .unwrap();
    let dataframe = DataFrame::new(3, vec![days.into()]).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("before-march-1900.xls");
    block_on_ready(FileExportService::new().export_dataframe(
        &dataframe,
        target.to_str().unwrap(),
        super::super::FileFormat::Excel,
    ))
    .unwrap();
    let mut workbook = Xls::new(std::io::Cursor::new(std::fs::read(target).unwrap())).unwrap();
    let range = workbook.worksheet_range("Data").unwrap();
    for (row, serial) in [(1, 1.0), (2, 59.0), (3, 61.0)] {
        assert!(matches!(range.get((row, 0)), Some(Data::DateTime(value))
            if value.as_f64() == serial));
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn rejected_biff8_data_keeps_existing_target_and_stages_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("result.xls");
    std::fs::write(&target, b"original").unwrap();
    let service = FileExportService::new();
    for dataframe in [
        DataFrame::new(
            1,
            vec![Series::new("nested".into(), [Series::new("".into(), [1_i32])]).into()],
        )
        .unwrap(),
        DataFrame::new(
            1,
            vec![Series::new("huge".into(), ["x".repeat(4_001)]).into()],
        )
        .unwrap(),
        DataFrame::new(
            1,
            vec![Series::new("precision".into(), [9_007_199_254_740_992_i64]).into()],
        )
        .unwrap(),
        DataFrame::new(1, vec![Series::new("precision".into(), [u64::MAX]).into()]).unwrap(),
        DataFrame::new(1, vec![Series::new("precision".into(), [i64::MIN]).into()]).unwrap(),
    ] {
        assert!(
            block_on_ready(service.export_dataframe(
                &dataframe,
                target.to_str().unwrap(),
                super::super::FileFormat::Excel,
            ))
            .is_err()
        );
        assert_eq!(std::fs::read(&target).unwrap(), b"original");
    }
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
    let excessive_rows = DataFrame::new(
        MAX_XLS_ROWS,
        vec![Series::new("id".into(), vec![0_i32; MAX_XLS_ROWS]).into()],
    )
    .unwrap();
    assert!(encode_biff8_dataframe(&excessive_rows, None).is_err());
    let excessive_columns = DataFrame::new(
        1,
        (0..=MAX_XLS_COLUMNS)
            .map(|index| Series::new(format!("c{index}").into(), [index as i32]).into())
            .collect(),
    )
    .unwrap();
    assert!(encode_biff8_dataframe(&excessive_columns, None).is_err());
    let oversized_payload = DataFrame::new(
        2_300,
        vec![Series::new("text".into(), vec!["x".repeat(1_000); 2_300]).into()],
    )
    .unwrap();
    assert!(encode_biff8_dataframe(&oversized_payload, None).is_err());
}
