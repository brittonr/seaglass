#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_lists_prefix_inventory_with_redacted_receipt() -> Result<(), String> {
    let provider = s3_provider();
    provider
        .client
        .insert("datasets/b.parquet", b"bbbb".to_vec());
    provider.client.insert("datasets/a.parquet", b"aa".to_vec());
    provider
        .client
        .insert("logs/ignored.parquet", b"ignored".to_vec());
    let source = provider
        .source(&SourceRequest {
            provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
            endpoint: S3_OBJECT_STORE_INVENTORY_ENDPOINT.to_string(),
            params: s3_inventory_params("datasets/", 10),
            limits: s3_inventory_abi_limits(),
            allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
        })
        .map_err(|error| error.to_string())?;
    assert_eq!(source.receipt.mode, ExecutionMode::SourceRead);
    assert_eq!(source.output_schema, s3_inventory_schema());
    assert_eq!(source.output.row_count, Some(2));
    let bytes = source
        .output
        .bytes
        .as_ref()
        .ok_or("missing inventory bytes")?;
    let inventory: S3PrefixInventoryMaterial =
        serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    assert_eq!(inventory.object_count, 2);
    assert_eq!(inventory.total_size_bytes, 6);
    assert!(!inventory.is_truncated);
    assert_eq!(inventory.entries[0].key, "datasets/a.parquet");
    assert_eq!(inventory.entries[1].key, "datasets/b.parquet");
    assert!(inventory.entries[0].etag_hash.is_some());
    let receipt = serde_json::to_string(&source.receipt).map_err(|error| error.to_string())?;
    assert!(!receipt.contains("cred://s3/test"));
    assert!(!receipt.contains("datasets/"));
    assert!(!receipt.contains("etag-secret-free"));
    Ok(())
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_lists_prefix_inventory_with_continuation() -> Result<(), String> {
    let provider = s3_provider();
    for key in [
        "datasets/a.parquet",
        "datasets/b.parquet",
        "datasets/c.parquet",
    ] {
        provider.client.insert(key, vec![1, 2]);
    }
    let mut params = s3_inventory_params("datasets/", 1);
    params.insert(
        S3_CONTINUATION_AFTER_PARAM.to_string(),
        AbiValue::String("datasets/a.parquet".to_string()),
    );
    let source = provider
        .source(&SourceRequest {
            provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
            endpoint: S3_OBJECT_STORE_INVENTORY_ENDPOINT.to_string(),
            params,
            limits: s3_inventory_abi_limits(),
            allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
        })
        .map_err(|error| error.to_string())?;
    let inventory: S3PrefixInventoryMaterial = serde_json::from_slice(
        source
            .output
            .bytes
            .as_ref()
            .ok_or("missing inventory bytes")?,
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(inventory.entries.len(), 1);
    assert_eq!(inventory.entries[0].key, "datasets/b.parquet");
    assert!(inventory.is_truncated);
    assert!(inventory.continuation_after_hash.is_some());
    assert!(inventory.next_continuation_after_hash.is_some());
    let receipt = serde_json::to_string(&source.receipt).map_err(|error| error.to_string())?;
    assert!(!receipt.contains("datasets/a.parquet"));
    assert!(!receipt.contains("datasets/b.parquet"));
    Ok(())
}
