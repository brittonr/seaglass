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
fn malformed_fails_closed() {
    let Some(error) = super::err_or_return(
        super::super::json::bytes(b"[{ malformed ]"),
        "malformed JSON should fail",
    ) else {
        return;
    };

    assert!(matches!(error, super::super::FileImportError::JsonError(_)));
}
