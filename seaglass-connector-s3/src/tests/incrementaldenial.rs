#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_rejects_incremental_object_bound() {
    let provider = s3_provider();
    provider.client.insert("datasets/large.arrow", vec![1; 16]);
    let request = incremental_request(s3_incremental_params(
        "datasets/",
        TestReadMode(S3_READ_MODE_OBJECT_WINDOW),
        10,
    ));

    assert!(provider.source(&request).is_err());
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_rejects_incremental_policy_violations() {
    let provider = s3_provider();
    let request = incremental_request(s3_incremental_params(
        "datasets/",
        TestReadMode(S3_READ_MODE_OBJECT_WINDOW),
        10,
    ));
    assert!(provider.source(&request).is_ok());
    assert!(
        provider
            .source(&SourceRequest {
                params: s3_incremental_params(
                    "logs/",
                    TestReadMode(S3_READ_MODE_OBJECT_WINDOW),
                    10,
                ),
                ..request.clone()
            })
            .is_err()
    );
    assert!(
        provider
            .source(&SourceRequest {
                params: s3_incremental_params("datasets/", TestReadMode("unbounded"), 10),
                ..request.clone()
            })
            .is_err()
    );
    let mut missing_bookmark =
        s3_incremental_params("datasets/", TestReadMode(S3_READ_MODE_BOOKMARK_RESUME), 10);
    assert!(
        provider
            .source(&SourceRequest {
                params: missing_bookmark.clone(),
                ..request.clone()
            })
            .is_err()
    );
    missing_bookmark.insert(
        S3_BOOKMARK_REF_PARAM.to_string(),
        AbiValue::String("foreign-bookmark".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                params: missing_bookmark,
                ..request.clone()
            })
            .is_err()
    );
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_rejects_incremental_control_parameters() {
    let provider = s3_provider();
    let request = incremental_request(s3_incremental_params(
        "datasets/",
        TestReadMode(S3_READ_MODE_OBJECT_WINDOW),
        10,
    ));
    let mut bad_offset =
        s3_incremental_params("datasets/", TestReadMode(S3_READ_MODE_OBJECT_WINDOW), 10);
    bad_offset.insert(
        S3_CONTINUATION_AFTER_PARAM.to_string(),
        AbiValue::String("other/a.arrow".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                params: bad_offset,
                ..request.clone()
            })
            .is_err()
    );
    let mut raw_secret =
        s3_incremental_params("datasets/", TestReadMode(S3_READ_MODE_OBJECT_WINDOW), 10);
    raw_secret.insert(
        "secret_access_key".to_string(),
        AbiValue::String("[REDACTED]".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                params: raw_secret,
                ..request
            })
            .is_err()
    );
}
