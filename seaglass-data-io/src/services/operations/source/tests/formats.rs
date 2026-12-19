#[test]
fn csv_import_detects_the_file_dialect() {
    let service = super::super::FileImportService::new();
    let directory = tempfile::tempdir().expect("temp directory should be created");
    let cases = [
        ("semicolon.csv", "name;age\nAda;30\nGrace;40\n", 2),
        ("tab.csv", "name\tage\nAda\t30\n", 2),
        ("pipe.csv", "name|age\nAda|30\n", 2),
        ("quoted.csv", "\"Last, First\",Age\n\"Doe, Jane\",34\n", 2),
    ];
    for (name, content, expected_width) in cases {
        let path = directory.path().join(name);
        std::fs::write(&path, content).expect("fixture should write");
        let Some(result) = super::block_on_ready(
            service.import_file(path.to_str().unwrap(), Some(super::super::super::FileFormat::Csv)),
        ) else {
            return;
        };
        let Some(dataframe) = super::ok_or_return(result, "detected CSV dialect should import")
        else {
            return;
        };
        assert_eq!(
            dataframe.width(),
            expected_width,
            "{name} should split on its real separator"
        );
        assert_eq!(
            dataframe.height(),
            if name == "semicolon.csv" { 2 } else { 1 },
            "{name} should keep every data row"
        );
        assert!(
            !dataframe
                .get_column_names()
                .iter()
                .any(|column| column.as_str().contains(';')
                    || column.as_str().contains('\t')
                    || column.as_str().contains('|')),
            "{name} must not keep the separator inside a column name"
        );
    }
}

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
