#[cfg(feature = "object-store-s3-adapter")]
fn table_object(ids: &[i64], names: &[&str]) -> polars_core::prelude::DataFrame {
    polars_core::df!("id" => ids, "name" => names).expect("test table should build")
}

#[cfg(feature = "object-store-s3-adapter")]
fn encode_table_object(
    format: DataPlaneFormat,
    mut frame: polars_core::prelude::DataFrame,
) -> Vec<u8> {
    use polars_io::SerWriter;

    let mut bytes = Vec::new();
    match format {
        DataPlaneFormat::Parquet => polars_io::prelude::ParquetWriter::new(&mut bytes)
            .with_compression(polars_io::prelude::ParquetCompression::Snappy)
            .finish(&mut frame)
            .map(|_| ()),
        DataPlaneFormat::ArrowIpc => {
            polars_io::prelude::IpcWriter::new(&mut bytes).finish(&mut frame)
        }
    }
    .expect("test object should encode");
    bytes
}

#[cfg(feature = "object-store-s3-adapter")]
fn decode_table_payload(
    format: DataPlaneFormat,
    payload: &DataPlanePayload,
) -> Result<polars_core::prelude::DataFrame, String> {
    use polars_io::SerReader;

    let bytes = payload
        .bytes
        .as_deref()
        .ok_or_else(|| "incremental read should return inline bytes".to_string())?;
    let cursor = std::io::Cursor::new(bytes);
    match format {
        DataPlaneFormat::Parquet => polars_io::prelude::ParquetReader::new(cursor).finish(),
        DataPlaneFormat::ArrowIpc => polars_io::prelude::IpcReader::new(cursor).finish(),
    }
    .map_err(|error| error.to_string())
}

#[cfg(feature = "object-store-s3-adapter")]
fn table_incremental_params(
    mode: TestReadMode<'_>,
    max_objects: i64,
    format: TestObjectFormat<'_>,
) -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = s3_incremental_params("datasets/", mode, max_objects);
    params.insert(
        S3_FORMAT_PARAM.to_string(),
        AbiValue::String(format.0.to_string()),
    );
    params.insert(S3_MAX_OBJECT_BYTES_PARAM.to_string(), AbiValue::I64(2048));
    params.insert(S3_MAX_AGGREGATE_BYTES_PARAM.to_string(), AbiValue::I64(8192));
    params
}

#[cfg(feature = "object-store-s3-adapter")]
fn insert_table_objects(
    provider: &S3ObjectStoreIoProvider<FakeS3Client>,
    format: DataPlaneFormat,
    extension: &str,
) {
    // Inserted out of key order: the window is ordered by key, not insertion.
    provider.client.insert(
        &format!("datasets/b.{extension}"),
        encode_table_object(format, table_object(&[3], &["carol"])),
    );
    provider.client.insert(
        &format!("datasets/a.{extension}"),
        encode_table_object(format, table_object(&[1, 2], &["alice", "bob"])),
    );
    provider.client.insert(
        &format!("datasets/c.{extension}"),
        encode_table_object(format, table_object(&[4, 5, 6], &["dave", "erin", "frank"])),
    );
}

#[cfg(feature = "object-store-s3-adapter")]
fn assert_window_table(
    format: DataPlaneFormat,
    output: &DataPlanePayload,
    expected: polars_core::prelude::DataFrame,
) -> Result<(), String> {
    let table = decode_table_payload(format, output)?;
    assert_eq!(output.format, format);
    assert_eq!(output.row_count, Some(expected.height() as u64));
    assert!(
        table.equals(&expected),
        "window table should equal the objects' rows in key order: {table:?}"
    );
    Ok(())
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_reads_incremental_parquet_objects_as_one_table_with_bookmark_receipt(
) -> Result<(), String> {
    let provider = s3_provider();
    insert_table_objects(&provider, DataPlaneFormat::Parquet, "parquet");
    let source = provider
        .source(&incremental_request(table_incremental_params(
            TestReadMode(S3_READ_MODE_FULL_SCAN),
            2,
            TestObjectFormat("parquet"),
        )))
        .map_err(|error| error.to_string())?;
    assert_window_table(
        DataPlaneFormat::Parquet,
        &source.output,
        table_object(&[1, 2, 3], &["alice", "bob", "carol"]),
    )?;
    assert_eq!(source.receipt.mode, ExecutionMode::SourceRead);
    let receipt = serde_json::to_string(&source.receipt).map_err(|error| error.to_string())?;
    assert!(receipt.contains("s3-object-store-incremental"));
    assert!(receipt.contains("next_bookmark_hash="));
    assert!(receipt.contains(";objects=2;"));
    assert!(receipt.contains(";rows=3;"));
    assert!(receipt.contains("truncated=true"));
    assert!(!receipt.contains("cred://s3/test"));
    assert!(!receipt.contains("datasets/a.parquet"));
    assert!(!receipt.contains("etag-secret-free"));
    Ok(())
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_reads_incremental_arrow_ipc_objects_as_one_table(
) -> Result<(), String> {
    let provider = s3_provider();
    insert_table_objects(&provider, DataPlaneFormat::ArrowIpc, "arrow");
    let source = provider
        .source(&incremental_request(table_incremental_params(
            TestReadMode(S3_READ_MODE_FULL_SCAN),
            10,
            TestObjectFormat("arrow_ipc"),
        )))
        .map_err(|error| error.to_string())?;
    assert_window_table(
        DataPlaneFormat::ArrowIpc,
        &source.output,
        table_object(
            &[1, 2, 3, 4, 5, 6],
            &["alice", "bob", "carol", "dave", "erin", "frank"],
        ),
    )?;
    let receipt = serde_json::to_string(&source.receipt).map_err(|error| error.to_string())?;
    assert!(receipt.contains(";objects=3;"));
    assert!(receipt.contains(";rows=6;"));
    assert!(receipt.contains("truncated=false"));
    Ok(())
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_resumes_incremental_objects_from_bookmark() -> Result<(), String> {
    let provider = s3_provider();
    insert_table_objects(&provider, DataPlaneFormat::Parquet, "parquet");
    let mut params = table_incremental_params(
        TestReadMode(S3_READ_MODE_BOOKMARK_RESUME),
        10,
        TestObjectFormat("parquet"),
    );
    params.insert(
        S3_CONTINUATION_AFTER_PARAM.to_string(),
        AbiValue::String("datasets/a.parquet".to_string()),
    );
    params.insert(
        S3_BOOKMARK_REF_PARAM.to_string(),
        AbiValue::String("s3-bookmark:approved-window".to_string()),
    );
    let source = provider
        .source(&incremental_request(params))
        .map_err(|error| error.to_string())?;
    assert_window_table(
        DataPlaneFormat::Parquet,
        &source.output,
        table_object(&[3, 4, 5, 6], &["carol", "dave", "erin", "frank"]),
    )?;
    let receipt = serde_json::to_string(&source.receipt).map_err(|error| error.to_string())?;
    assert!(receipt.contains("bookmark_ref_hash="));
    assert!(!receipt.contains("s3-bookmark:approved-window"));
    assert!(!receipt.contains("datasets/a.parquet"));
    Ok(())
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_refuses_incremental_objects_with_differing_schemas() {
    for (format, label, extension) in [
        (DataPlaneFormat::Parquet, "parquet", "parquet"),
        (DataPlaneFormat::ArrowIpc, "arrow_ipc", "arrow"),
    ] {
        let provider = s3_provider();
        provider.client.insert(
            &format!("datasets/a.{extension}"),
            encode_table_object(format, table_object(&[1], &["alice"])),
        );
        provider.client.insert(
            &format!("datasets/b.{extension}"),
            encode_table_object(
                format,
                polars_core::df!("id" => &[2_i64], "score" => &[0.5_f64])
                    .expect("test table should build"),
            ),
        );
        let error = provider
            .source(&incremental_request(table_incremental_params(
                TestReadMode(S3_READ_MODE_FULL_SCAN),
                10,
                TestObjectFormat(label),
            )))
            .expect_err("differing object schemas must fail closed");
        assert!(
            matches!(
                &error,
                TransformRegistryError::LocalEndpointDenied { reason, .. }
                    if reason.contains("differing schemas")
            ),
            "unexpected {label} error: {error}"
        );
    }
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_refuses_incremental_objects_that_are_not_table_files() {
    let provider = s3_provider();
    provider.client.insert(
        "datasets/a.parquet",
        encode_table_object(DataPlaneFormat::Parquet, table_object(&[1], &["alice"])),
    );
    provider
        .client
        .insert("datasets/b.parquet", b"not a parquet file".to_vec());
    let error = provider
        .source(&incremental_request(table_incremental_params(
            TestReadMode(S3_READ_MODE_FULL_SCAN),
            10,
            TestObjectFormat("parquet"),
        )))
        .expect_err("opaque object bytes must fail closed");
    assert!(
        matches!(&error, TransformRegistryError::LocalEndpointFailed { .. }),
        "unexpected error: {error}"
    );
    assert!(!error.to_string().contains("datasets/b.parquet"));
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_refuses_incremental_window_over_row_limit() {
    let provider = s3_provider();
    let ids = (0..20).collect::<Vec<i64>>();
    let names = vec!["row"; ids.len()];
    for key in ["datasets/a.parquet", "datasets/b.parquet"] {
        provider.client.insert(
            key,
            encode_table_object(DataPlaneFormat::Parquet, table_object(&ids, &names)),
        );
    }
    let error = provider
        .source(&incremental_request(table_incremental_params(
            TestReadMode(S3_READ_MODE_FULL_SCAN),
            10,
            TestObjectFormat("parquet"),
        )))
        .expect_err("40 rows exceed the 32-row ABI limit");
    assert!(
        matches!(
            &error,
            TransformRegistryError::LocalEndpointDenied { reason, .. }
                if reason.contains("row limit")
        ),
        "unexpected error: {error}"
    );
    assert!(!error.to_string().contains("datasets/a.parquet"));
}
