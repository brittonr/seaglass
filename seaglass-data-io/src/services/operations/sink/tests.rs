use super::*;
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
fn json_export_writes_round_trippable_array() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("result.json");
    let dataframe = df!("name" => ["alice", "bob"], "count" => [1i64, 2i64])
        .expect("dataframe should be created");
    let service = FileExportService::new();

    block_on_ready(service.export_dataframe(
        &dataframe,
        target.to_str().expect("target should be utf-8"),
        super::super::FileFormat::Json,
    ))
    .expect("json export should succeed");

    let bytes = std::fs::read(&target).expect("json should be written");
    let round_tripped = crate::json::read_json_to_dataframe(&bytes)
        .expect("service JSON export should import through parser");
    assert_eq!(round_tripped.height(), dataframe.height());
    assert_eq!(round_tripped.width(), dataframe.width());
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
    let dataframe = df!("name" => ["alice", "bob"], "count" => ["1", "2"]).expect("dataframe");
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
    assert!(written.contains("<dataset>"));
    assert!(written.contains("<data>"));
    assert_eq!(round_tripped.height(), 2);
    assert_eq!(round_tripped.width(), 2);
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
fn native_excel_writes_xlsx_workbook() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("result.xlsx");
    let dataframe =
        df!("name" => ["alice"], "count" => [1i32]).expect("dataframe should be created");
    let service = FileExportService::new();

    block_on_ready(service.export_dataframe(
        &dataframe,
        target.to_str().expect("target should be utf-8"),
        super::super::FileFormat::Excel,
    ))
    .expect("native xlsx export should succeed");

    let bytes = std::fs::read(&target).expect("xlsx should be written");
    assert!(bytes.windows(4).any(|window| window == b"PK\x03\x04"));
    assert!(bytes
        .windows(b"xl/workbook.xml".len())
        .any(|window| window == b"xl/workbook.xml"));
}

#[test]
fn legacy_excel_rejects_before_target_side_effects() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let target = directory.path().join("result.xls");
    let dataframe =
        df!("name" => ["alice"], "count" => [1i32]).expect("dataframe should be created");
    let service = FileExportService::new();

    let result = block_on_ready(service.export_dataframe(
        &dataframe,
        target.to_str().expect("target should be utf-8"),
        super::super::FileFormat::Excel,
    ));

    assert!(matches!(
        result,
        Err(FileExportError::UnsupportedFormat(message))
            if message == "only native .xlsx Excel sinks are supported; legacy .xls and macro-enabled .xlsm workbooks remain unsupported"
    ));
    assert!(!target.exists());
    let temp_entries = std::fs::read_dir(directory.path())
        .expect("directory should be readable")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(temp_entries, 0);
}
