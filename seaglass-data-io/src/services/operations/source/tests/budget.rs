use std::io::Write;

#[test]
fn csv_allows_small_input() {
    let Some(directory) = super::tempdir_or_return("tempdir should be created") else {
        return;
    };
    let input = directory.path().join("input.csv");
    let Some(()) = super::ok_or_return(
        std::fs::write(&input, "name,count\nalice,1\n"),
        "csv should be written",
    ) else {
        return;
    };
    let Some(input_path) = super::path_str_or_return(&input, "csv input") else {
        return;
    };
    let service = super::super::FileImportService::with_max_file_size_mib(
        crate::file::validation::FileSizeLimitMebibytes(1),
    );

    let Some(result) = super::block_on_ready(
        service.import_file(input_path, Some(super::super::super::FileFormat::Csv)),
    ) else {
        return;
    };
    let Some(dataframe) = super::ok_or_return(result, "in-budget csv should import") else {
        return;
    };

    assert_eq!(dataframe.height(), 1);
    assert_eq!(dataframe.width(), 2);
}

#[test]
fn oversized_csv_rejected_before_parsing() {
    let Some(directory) = super::tempdir_or_return("tempdir should be created") else {
        return;
    };
    let input = directory.path().join("oversized.csv");
    let Some(()) = super::ok_or_return(
        std::fs::write(&input, "not,a,valid,csv\n\"unterminated"),
        "csv should write",
    ) else {
        return;
    };
    let Some(input_path) = super::path_str_or_return(&input, "oversized csv input") else {
        return;
    };
    let service = super::super::FileImportService::with_max_file_size_mib(
        crate::file::validation::FileSizeLimitMebibytes(0),
    );

    assert!(input.exists(), "oversized csv fixture should exist");
    let Some(result) = super::block_on_ready(
        service.import_file(input_path, Some(super::super::super::FileFormat::Csv)),
    ) else {
        return;
    };

    assert!(matches!(
        result,
        Err(super::super::FileImportError::FileTooLarge {
            size_bytes,
            max_bytes: 0
        }) if size_bytes > 0
    ));
}

#[test]
fn oversized_parquet_rejected_before_reader_construction() {
    let Some(directory) = super::tempdir_or_return("tempdir should be created") else {
        return;
    };
    let input = directory.path().join("oversized.parquet");
    let Some(mut file) = super::ok_or_return(
        std::fs::File::create(&input),
        "parquet placeholder should create",
    ) else {
        return;
    };
    let Some(()) = super::ok_or_return(file.write_all(b"not parquet"), "placeholder should write")
    else {
        return;
    };
    let Some(input_path) = super::path_str_or_return(&input, "oversized parquet input") else {
        return;
    };
    let service = super::super::FileImportService::with_max_file_size_mib(
        crate::file::validation::FileSizeLimitMebibytes(0),
    );

    assert!(input.exists(), "oversized parquet fixture should exist");
    let Some(result) = super::block_on_ready(
        service.import_file(input_path, Some(super::super::super::FileFormat::Parquet)),
    ) else {
        return;
    };

    assert!(matches!(
        result,
        Err(super::super::FileImportError::FileTooLarge {
            size_bytes,
            max_bytes: 0
        }) if size_bytes > 0
    ));
}

#[test]
fn legacy_excel_rejects_before_metadata() {
    let service = super::super::FileImportService::new();
    let Some(directory) = super::tempdir_or_return("tempdir should be created") else {
        return;
    };
    let missing = directory.path().join("missing.xls");
    let Some(missing_path) = super::path_str_or_return(&missing, "missing Excel input") else {
        return;
    };
    assert!(
        !missing.exists(),
        "legacy Excel fixture should remain missing"
    );

    let Some(result) = super::block_on_ready(
        service.import_file(missing_path, Some(super::super::super::FileFormat::Excel)),
    ) else {
        return;
    };

    assert!(matches!(
        result,
        Err(super::super::FileImportError::UnsupportedFormat(message))
            if message == "only native .xlsx Excel sources are supported; legacy .xls and macro-enabled .xlsm workbooks remain unsupported"
    ));
}

#[test]
fn unknown_extension_auto_fails_closed_instead_of_csv_fallback() {
    let Some(directory) = super::tempdir_or_return("tempdir should be created") else {
        return;
    };
    let input = directory.path().join("input.unknown");
    let Some(()) = super::ok_or_return(
        std::fs::write(&input, "name,count\nalice,1\n"),
        "csv-like content should write",
    ) else {
        return;
    };
    let Some(input_path) = super::path_str_or_return(&input, "unknown-extension input") else {
        return;
    };
    let service = super::super::FileImportService::new();

    assert!(input.exists(), "unknown-extension fixture should exist");
    let Some(result) = super::block_on_ready(service.import_file(input_path, None)) else {
        return;
    };

    assert!(matches!(
        result,
        Err(super::super::FileImportError::UnsupportedFormat(message))
            if message == "Could not detect file format"
    ));
}

#[test]
fn explicit_csv_still_allows_unknown_extension() {
    let Some(directory) = super::tempdir_or_return("tempdir should be created") else {
        return;
    };
    let input = directory.path().join("input.unknown");
    let Some(()) = super::ok_or_return(
        std::fs::write(&input, "name,count\nalice,1\n"),
        "csv-like content should write",
    ) else {
        return;
    };
    let Some(input_path) =
        super::path_str_or_return(&input, "explicit csv unknown-extension input")
    else {
        return;
    };
    let service = super::super::FileImportService::new();

    let Some(result) = super::block_on_ready(
        service.import_file(input_path, Some(super::super::super::FileFormat::Csv)),
    ) else {
        return;
    };
    let Some(dataframe) = super::ok_or_return(
        result,
        "explicit CSV format should import regardless of extension",
    ) else {
        return;
    };

    assert_eq!(dataframe.height(), 1);
    assert_eq!(dataframe.width(), 2);
}
