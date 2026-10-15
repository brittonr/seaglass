use super::*;

#[test]
fn tabular_detection_includes_native_excel_source_sink_support() {
    let excel = FileFormat::from_filename("workbook.xlsx").expect("xlsx should be detected");

    assert_eq!(excel, FileFormat::Excel);
    assert!(excel
        .tabular_file_support(TabularFileDirection::Source, TabularFilePlatform::Native)
        .is_supported());
    assert!(excel
        .tabular_file_support(TabularFileDirection::Sink, TabularFilePlatform::Native)
        .is_supported());
}

#[test]
fn native_tabular_support_includes_executable_handlers() {
    for format in [
        FileFormat::Csv,
        FileFormat::Json,
        FileFormat::Parquet,
        FileFormat::Excel,
        FileFormat::Xml,
    ] {
        assert!(format
            .tabular_file_support(TabularFileDirection::Source, TabularFilePlatform::Native)
            .is_supported());
        assert!(format
            .tabular_file_support(TabularFileDirection::Sink, TabularFilePlatform::Native)
            .is_supported());
    }
}

#[test]
fn wasm_path_based_parquet_is_not_tabular_file_io_supported() {
    for direction in [TabularFileDirection::Source, TabularFileDirection::Sink] {
        let capability =
            FileFormat::Parquet.tabular_file_support(direction, TabularFilePlatform::Wasm);

        assert_eq!(
            capability.unsupported_reason(),
            Some("Parquet file source/sink support is native-only in the current file service")
        );
    }
}

#[test]
fn wasm_path_based_excel_is_not_tabular_file_io_supported() {
    for direction in [TabularFileDirection::Source, TabularFileDirection::Sink] {
        let capability =
            FileFormat::Excel.tabular_file_support(direction, TabularFilePlatform::Wasm);

        assert_eq!(
            capability.unsupported_reason(),
            Some("Excel .xlsx file source/sink support is native-only in the current file service")
        );
    }
}

#[test]
fn wasm_path_based_json_and_xml_are_native_only() {
    for (format, expected_message) in [
        (
            FileFormat::Json,
            "JSON path-based file source/sink support is native-only",
        ),
        (
            FileFormat::Xml,
            "generated-shape XML path-based file source/sink support is native-only",
        ),
    ] {
        for direction in [TabularFileDirection::Source, TabularFileDirection::Sink] {
            let capability = format.tabular_file_support(direction, TabularFilePlatform::Wasm);

            assert!(
                capability
                    .unsupported_reason()
                    .is_some_and(|reason| reason.contains(expected_message)),
                "unexpected support reason for {format:?} {direction:?}: {:?}",
                capability.unsupported_reason()
            );
        }
    }
}

#[test]
fn yaml_and_toml_are_outside_tabular_source_sink_matrix() {
    for format in [FileFormat::Yaml, FileFormat::Toml] {
        let capability =
            format.tabular_file_support(TabularFileDirection::Source, TabularFilePlatform::Native);

        assert_eq!(
                capability.unsupported_reason(),
                Some(
                    "format is not part of the CSV/Parquet/Excel/JSON/generated XML tabular source/sink matrix"
                )
            );
    }
}
