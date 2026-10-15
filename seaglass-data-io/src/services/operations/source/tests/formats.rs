#[test]
fn supported_list_only_includes_executable_paths() {
    let service = super::super::FileImportService::new();

    #[cfg(not(target_arch = "wasm32"))]
    assert_eq!(
        service.supported_formats(),
        vec![
            super::super::super::FileFormat::Csv,
            super::super::super::FileFormat::Json,
            super::super::super::FileFormat::Parquet,
            super::super::super::FileFormat::Excel,
            super::super::super::FileFormat::Xml,
        ]
    );

    #[cfg(target_arch = "wasm32")]
    assert!(service.supported_formats().is_empty());
}

#[test]
fn preserves_source_paths_reject_before_file_reads_even_with_explicit_csv_format() {
    let service = super::super::FileImportService::new();
    for source_path in ["missing-source.pr", "missing-source.prb"] {
        let Some(result) = super::block_on_ready(
            service.import_file(source_path, Some(super::super::super::FileFormat::Csv)),
        ) else {
            return;
        };
        let Some(error) = super::err_or_return(result, "Preserves source should reject") else {
            return;
        };
        assert!(matches!(
            error,
            super::super::FileImportError::UnsupportedFormat(ref message)
                if message == crate::formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
        ));
    }
}

#[test]
fn preserves_source_validation_rejects_before_existence_or_readability_checks() {
    let service = super::super::FileImportService::new();
    let error = service
        .validate_file("missing-source.pr")
        .expect_err("Preserves validation should fail at the tabular gate");

    assert!(matches!(
        error,
        super::super::FileImportError::UnsupportedFormat(ref message)
            if message == crate::formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
    ));
}
