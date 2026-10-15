#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_rejects_sink_admission_violations() {
    let provider = s3_provider();
    let mut missing_idempotency = admitted_sink_params("datasets/output.arrow");
    assert!(
        missing_idempotency
            .remove(S3_IDEMPOTENCY_KEY_PARAM)
            .is_some()
    );
    assert!(
        provider
            .sink(&sink_request(
                missing_idempotency,
                data_payload(b"payload".to_vec()),
                s3_capabilities(ProviderCapability::SinkWrite),
            ))
            .is_err()
    );
    assert!(
        provider
            .sink(&sink_request(
                admitted_sink_params("datasets/output.arrow"),
                data_payload(b"payload".to_vec()),
                vec![
                    ProviderCapability::SinkWrite,
                    ProviderCapability::CredentialRef,
                ],
            ))
            .is_err()
    );
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_rejects_sink_authority_violations() {
    let provider = s3_provider();
    let mut denied_region = admitted_sink_params("datasets/output.arrow");
    denied_region.insert(
        S3_REGION_PARAM.to_string(),
        AbiValue::String("us-denied-1".to_string()),
    );
    assert!(
        provider
            .sink(&sink_request(
                denied_region,
                data_payload(b"payload".to_vec()),
                s3_capabilities(ProviderCapability::SinkWrite),
            ))
            .is_err()
    );
    let mut denied_credential = admitted_sink_params("datasets/output.arrow");
    denied_credential.insert(
        S3_CREDENTIAL_REF_PARAM.to_string(),
        AbiValue::String("cred://s3/denied".to_string()),
    );
    assert!(
        provider
            .sink(&sink_request(
                denied_credential,
                data_payload(b"payload".to_vec()),
                s3_capabilities(ProviderCapability::SinkWrite),
            ))
            .is_err()
    );
    let mut denied_bucket = admitted_sink_params("datasets/output.arrow");
    denied_bucket.insert(
        S3_BUCKET_PARAM.to_string(),
        AbiValue::String("denied-bucket".to_string()),
    );
    assert!(
        provider
            .sink(&sink_request(
                denied_bucket,
                data_payload(b"payload".to_vec()),
                s3_capabilities(ProviderCapability::SinkWrite),
            ))
            .is_err()
    );
    assert!(
        provider
            .sink(&sink_request(
                admitted_sink_params("../escape.arrow"),
                data_payload(b"payload".to_vec()),
                s3_capabilities(ProviderCapability::SinkWrite),
            ))
            .is_err()
    );
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_rejects_sink_payload_violations_before_client_effects() {
    let provider = s3_provider();
    let mut unsupported_format = admitted_sink_params("datasets/output.arrow");
    unsupported_format.insert(
        S3_FORMAT_PARAM.to_string(),
        AbiValue::String("json".to_string()),
    );
    assert!(
        provider
            .sink(&sink_request(
                unsupported_format,
                data_payload(b"payload".to_vec()),
                s3_capabilities(ProviderCapability::SinkWrite),
            ))
            .is_err()
    );
    let mut unsupported_mode = admitted_sink_params("datasets/output.arrow");
    unsupported_mode.insert(
        S3_WRITE_MODE_PARAM.to_string(),
        AbiValue::String("append".to_string()),
    );
    assert!(
        provider
            .sink(&sink_request(
                unsupported_mode,
                data_payload(b"payload".to_vec()),
                s3_capabilities(ProviderCapability::SinkWrite),
            ))
            .is_err()
    );
    let mut invalid_schema = data_payload(b"payload".to_vec());
    invalid_schema.schema_hash.clear();
    assert!(
        provider
            .sink(&sink_request(
                admitted_sink_params("datasets/output.arrow"),
                invalid_schema,
                s3_capabilities(ProviderCapability::SinkWrite),
            ))
            .is_err()
    );
    assert!(
        provider
            .client
            .get_object(approved_object_target("datasets/output.arrow"))
            .is_err()
    );
}
