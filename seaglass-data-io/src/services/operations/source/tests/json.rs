#[test]
fn array_loads_tabular_rows() {
    let data = br#"[{"name":"Alice","age":30},{"name":"Bob","age":25}]"#;

    let Some(dataframe) =
        super::ok_or_return(super::super::json::bytes(data), "JSON array should import")
    else {
        return;
    };

    assert_eq!(dataframe.height(), 2);
    assert_eq!(dataframe.width(), 2);
    assert!(dataframe.column("name").is_ok());
    assert!(dataframe.column("age").is_ok());
}

#[test]
fn ndjson_loads_tabular_rows() {
    let data = b"{\"name\":\"Alice\",\"age\":30}\n{\"name\":\"Bob\",\"age\":25}\n";

    let Some(dataframe) =
        super::ok_or_return(super::super::json::bytes(data), "NDJSON should import")
    else {
        return;
    };

    assert_eq!(dataframe.height(), 2);
    assert_eq!(dataframe.width(), 2);
}

#[test]
fn late_columns_survive_in_flat_json_and_ndjson() {
    let array = format!("[{}{{\"id\":999,\"late\":42}}]", "{\"id\":1},".repeat(100));
    let ndjson = format!("{}{{\"id\":999,\"late\":42}}\n", "{\"id\":1}\n".repeat(100));
    for source in [&array, &ndjson] {
        let frame = super::super::json::bytes(source.as_bytes())
            .expect("late JSON columns must be inferred from every admitted row");
        assert_eq!(frame.height(), 101);
        let late = frame.column("late").unwrap().i64().unwrap();
        assert_eq!(late.get(0), None);
        assert_eq!(late.get(100), Some(42));
    }
}

#[test]
fn malformed_fails_closed() {
    let Some(error) = super::err_or_return(
        super::super::json::bytes(b"[{ malformed ]"),
        "malformed JSON should fail",
    ) else {
        return;
    };

    assert!(matches!(error, super::super::FileImportError::JsonError(_)));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn exported_json_paths_and_strings_import_with_null_scalar_cells() {
    use polars::prelude::*;

    let directory = tempfile::tempdir().expect("temporary directory");
    let exporter = crate::services::operations::sink::FileExportService::new();
    let importer = super::super::FileImportService::new();
    let frame = df!(
        "name" => [Some("Ada"), None, Some("Eve")],
        "count" => [Some(1i64), Some(-2), None],
        "enabled" => [Some(true), Some(false), None]
    )
    .expect("scalar dataframe");

    for filename in ["rows.JSON", "rows.JsOnL", "rows.NDJSON"] {
        let path = directory.path().join(filename);
        let path = path.to_str().expect("UTF-8 temp path");
        super::block_on_ready(exporter.export_dataframe(
            &frame,
            path,
            super::super::super::FileFormat::Json,
        ))
        .expect("export completes")
        .expect("JSON file exports");
        let bytes = std::fs::read(path).expect("JSON file readable");
        let rows: Vec<serde_json::Value> = if filename == "rows.JSON" {
            serde_json::from_slice(&bytes).expect("JSON array")
        } else {
            bytes
                .split(|byte| *byte == b'\n')
                .filter(|line| !line.is_empty())
                .map(|line| serde_json::from_slice(line).expect("JSON record"))
                .collect()
        };
        assert_eq!(
            rows,
            vec![
                serde_json::json!({"name":"Ada","count":1,"enabled":true}),
                serde_json::json!({"name":null,"count":-2,"enabled":false}),
                serde_json::json!({"name":"Eve","count":null,"enabled":null})
            ]
        );
        let imported = super::block_on_ready(importer.import_file(path, None))
            .expect("import completes")
            .expect("exported JSON path imports");
        assert_eq!(imported.height(), 3);
        assert_eq!(imported.column("name").unwrap().str().unwrap().get(1), None);
        assert_eq!(
            imported.column("count").unwrap().i64().unwrap().get(1),
            Some(-2)
        );
        assert_eq!(
            imported.column("enabled").unwrap().bool().unwrap().get(0),
            Some(true)
        );
        assert_eq!(
            imported.column("name").unwrap().str().unwrap().get(0),
            Some("Ada")
        );
        assert_eq!(
            imported.column("count").unwrap().i64().unwrap().get(2),
            None
        );
        assert_eq!(
            imported.column("enabled").unwrap().bool().unwrap().get(2),
            None
        );
        if filename == "rows.JsOnL" {
            let explicit = super::block_on_ready(
                importer.import_file(path, Some(super::super::super::FileFormat::Json)),
            )
            .expect("explicit import completes")
            .expect("explicit JSON format imports records");
            assert_eq!(
                explicit.column("count").unwrap().i64().unwrap().get(1),
                Some(-2)
            );
        }
    }

    let string = exporter
        .export_to_string(&frame, super::super::super::FileFormat::Json)
        .expect("JSON string export");
    let rows: serde_json::Value = serde_json::from_str(&string.content).expect("JSON document");
    assert_eq!(rows.as_array().unwrap().len(), 3);
    let path = directory.path().join("string.json");
    std::fs::write(&path, string.content).expect("write string export");
    let imported = super::block_on_ready(importer.import_file(path.to_str().unwrap(), None))
        .expect("import completes")
        .expect("JSON string imports");
    assert_eq!(
        imported.column("name").unwrap().str().unwrap().get(2),
        Some("Eve")
    );
    let empty = DataFrame::new(
        0,
        vec![Series::new("name".into(), Vec::<&str>::new()).into()],
    )
    .expect("empty dataframe");
    let empty_path = directory.path().join("empty.json");
    super::block_on_ready(exporter.export_dataframe(
        &empty,
        empty_path.to_str().unwrap(),
        super::super::super::FileFormat::Json,
    ))
    .expect("export completes")
    .expect("empty JSON file exports");
    let imported = super::block_on_ready(importer.import_file(empty_path.to_str().unwrap(), None))
        .expect("import completes")
        .expect("empty JSON array imports");
    assert_eq!(imported.height(), 0);
}
