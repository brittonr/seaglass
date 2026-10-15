#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_reads_incremental_objects_with_bookmark_receipt() -> Result<(), String>
{
    let provider = s3_provider();
    provider.client.insert("datasets/b.arrow", b"bb".to_vec());
    provider.client.insert("datasets/a.arrow", b"aa".to_vec());
    provider.client.insert("datasets/c.arrow", b"cc".to_vec());
    let source = provider
        .source(&SourceRequest {
            provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
            endpoint: S3_OBJECT_STORE_INCREMENTAL_READ_ENDPOINT.to_string(),
            params: s3_incremental_params("datasets/", TestReadMode(S3_READ_MODE_FULL_SCAN), 2),
            limits: s3_inventory_abi_limits(),
            allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
        })
        .map_err(|error| error.to_string())?;
    assert_eq!(source.output.bytes, Some(b"aabb".to_vec()));
    assert_eq!(source.output.row_count, Some(2));
    assert_eq!(source.receipt.mode, ExecutionMode::SourceRead);
    let receipt = serde_json::to_string(&source.receipt).map_err(|error| error.to_string())?;
    assert!(receipt.contains("s3-object-store-incremental"));
    assert!(receipt.contains("next_bookmark_hash="));
    assert!(receipt.contains("truncated=true"));
    assert!(!receipt.contains("cred://s3/test"));
    assert!(!receipt.contains("datasets/a.arrow"));
    assert!(!receipt.contains("etag-secret-free"));
    Ok(())
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_resumes_incremental_objects_from_bookmark() -> Result<(), String> {
    let provider = s3_provider();
    for key in ["datasets/a.arrow", "datasets/b.arrow", "datasets/c.arrow"] {
        provider.client.insert(key, vec![key.as_bytes()[9]]);
    }
    let mut params =
        s3_incremental_params("datasets/", TestReadMode(S3_READ_MODE_BOOKMARK_RESUME), 10);
    params.insert(
        S3_CONTINUATION_AFTER_PARAM.to_string(),
        AbiValue::String("datasets/a.arrow".to_string()),
    );
    params.insert(
        S3_BOOKMARK_REF_PARAM.to_string(),
        AbiValue::String("s3-bookmark:approved-window".to_string()),
    );
    let source = provider
        .source(&SourceRequest {
            provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
            endpoint: S3_OBJECT_STORE_INCREMENTAL_READ_ENDPOINT.to_string(),
            params,
            limits: s3_inventory_abi_limits(),
            allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
        })
        .map_err(|error| error.to_string())?;
    assert_eq!(source.output.bytes, Some(b"bc".to_vec()));
    let receipt = serde_json::to_string(&source.receipt).map_err(|error| error.to_string())?;
    assert!(receipt.contains("bookmark_ref_hash="));
    assert!(!receipt.contains("s3-bookmark:approved-window"));
    assert!(!receipt.contains("datasets/a.arrow"));
    Ok(())
}
