#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_rejects_inventory_prefix_and_bounds() {
    let provider = s3_provider();
    let request = inventory_request(s3_inventory_params("datasets/", 10));
    assert!(provider.source(&request).is_ok());
    assert!(
        provider
            .source(&SourceRequest {
                params: s3_inventory_params("", 10),
                ..request.clone()
            })
            .is_err()
    );
    assert!(
        provider
            .source(&SourceRequest {
                params: s3_inventory_params("logs/", 10),
                ..request.clone()
            })
            .is_err()
    );
    assert!(
        provider
            .source(&SourceRequest {
                params: s3_inventory_params("datasets/", 10_000),
                ..request
            })
            .is_err()
    );
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_rejects_inventory_control_parameters() {
    let provider = s3_provider();
    let request = inventory_request(s3_inventory_params("datasets/", 10));
    let mut delimiter = s3_inventory_params("datasets/", 10);
    delimiter.insert(
        S3_DELIMITER_PARAM.to_string(),
        AbiValue::String("/".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                params: delimiter,
                ..request.clone()
            })
            .is_err()
    );
    let mut raw_secret = s3_inventory_params("datasets/", 10);
    raw_secret.insert(
        "secret_access_key".to_string(),
        AbiValue::String("[REDACTED]".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                params: raw_secret,
                ..request.clone()
            })
            .is_err()
    );
    let mut bad_offset = s3_inventory_params("datasets/", 10);
    bad_offset.insert(
        S3_CONTINUATION_AFTER_PARAM.to_string(),
        AbiValue::String("other/a.parquet".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                params: bad_offset,
                ..request
            })
            .is_err()
    );
}
