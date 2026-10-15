#[test]
fn generated_path_loads_tabular_rows() {
    let Some(directory) = super::tempdir_or_return("tempdir should be created") else {
        return;
    };
    let input = directory.path().join("input.xml");
    let Some(()) = super::ok_or_return(
        std::fs::write(
            &input,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<dataset>
  <metadata><column_count>2</column_count><row_count>2</row_count></metadata>
  <data>
    <row><name>Alice</name><age>30</age></row>
    <row><name>Bob</name><age null="true"/></row>
  </data>
</dataset>"#,
        ),
        "generated XML should write",
    ) else {
        return;
    };
    let Some(input_path) = super::path_str_or_return(&input, "generated XML input") else {
        return;
    };
    let service = super::super::FileImportService::new();

    let Some(result) = super::block_on_ready(
        service.import_file(input_path, Some(super::super::super::FileFormat::Xml)),
    ) else {
        return;
    };
    let Some(dataframe) = super::ok_or_return(result, "generated XML should import") else {
        return;
    };

    assert_eq!(dataframe.height(), 2);
    assert_eq!(dataframe.width(), 2);
    assert!(dataframe.column("name").is_ok());
    assert!(dataframe.column("age").is_ok());
}

#[test]
fn arbitrary_path_fails_closed() {
    let Some(directory) = super::tempdir_or_return("tempdir should be created") else {
        return;
    };
    let input = directory.path().join("input.xml");
    let Some(()) = super::ok_or_return(
        std::fs::write(&input, "<root><item>Alice</item></root>"),
        "arbitrary XML should write",
    ) else {
        return;
    };
    let Some(input_path) = super::path_str_or_return(&input, "arbitrary XML input") else {
        return;
    };
    let service = super::super::FileImportService::new();

    assert!(input.exists(), "arbitrary XML fixture should exist");
    let Some(result) = super::block_on_ready(
        service.import_file(input_path, Some(super::super::super::FileFormat::Xml)),
    ) else {
        return;
    };
    let Some(error) = super::err_or_return(result, "arbitrary XML should fail closed") else {
        return;
    };

    assert!(
        matches!(error, super::super::FileImportError::XmlError(message) if message.contains("only Seaglass-generated XML datasets"))
    );
}
