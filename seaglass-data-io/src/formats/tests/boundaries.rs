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
