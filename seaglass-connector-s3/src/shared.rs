const fn s3_shared_sink_format(format: DataPlaneFormat) -> SharedSinkFormat {
    match format {
        DataPlaneFormat::ArrowIpc => SharedSinkFormat::ArrowIpc,
        DataPlaneFormat::Parquet => SharedSinkFormat::Parquet,
    }
}

fn validate_s3_shared_sink_policy(request: &SinkRequest) -> RegistryResult<()> {
    let endpoint = string_param(&request.params, S3_ENDPOINT_PARAM).unwrap_or_default();
    let bucket = string_param(&request.params, S3_BUCKET_PARAM).unwrap_or_default();
    let key = string_param(&request.params, S3_KEY_PARAM).unwrap_or_default();
    let target_identity =
        if endpoint.trim().is_empty() || bucket.trim().is_empty() || key.trim().is_empty() {
            String::new()
        } else {
            hash_redacted(&format!("{endpoint}:{bucket}:{key}"))
        };
    let credential_ref =
        string_param(&request.params, S3_CREDENTIAL_REF_PARAM).map(hash_sensitive_ref_redacted);
    let requested_mode = string_param(&request.params, S3_WRITE_MODE_PARAM);
    let write_mode = if requested_mode == Some(S3_WRITE_MODE_OVERWRITE) {
        SharedSinkWriteMode::Overwrite
    } else {
        SharedSinkWriteMode::Create
    };
    let idempotency_key = string_param(&request.params, S3_IDEMPOTENCY_KEY_PARAM);
    let facts = SharedSinkPolicyFacts {
        target: SharedSinkTargetFacts {
            kind: SharedSinkTargetKind::S3ObjectStore,
            identity: target_identity,
            authority_ref: credential_ref,
        },
        format: s3_shared_sink_format(request.input.format),
        write_mode,
        allow_overwrite: requested_mode == Some(S3_WRITE_MODE_OVERWRITE),
        require_idempotency: true,
        idempotency_key: idempotency_key.map(hash_redacted),
        supports_retry: true,
        timeout_millis: Some(S3_SHARED_POLICY_TIMEOUT_MILLIS),
        transaction_ref: None,
        bounds: SharedSinkBoundsFacts {
            max_rows: request.input.row_count,
            max_bytes: Some(request.input.byte_count),
        },
        accepted_schema_columns: Vec::new(),
        redaction_fields: vec![
            S3_ENDPOINT_PARAM.to_string(),
            S3_CREDENTIAL_REF_PARAM.to_string(),
        ],
    };
    debug_assert!(facts.require_idempotency);
    debug_assert_eq!(facts.target.kind, SharedSinkTargetKind::S3ObjectStore);
    ensure_shared_sink_admitted("s3 sink", &facts)
}
