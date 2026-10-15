fn validate_http_shared_sink_policy(
    request: &SinkRequest,
    require_idempotency: bool,
) -> RegistryResult<()> {
    let template_id = string_param(&request.params, HTTP_TEMPLATE_PARAM).unwrap_or_default();
    let endpoint_id = string_param(&request.params, HTTP_ENDPOINT_PARAM).unwrap_or_default();
    let target_identity = if template_id.trim().is_empty() || endpoint_id.trim().is_empty() {
        String::new()
    } else {
        hash_redacted(&format!("{template_id}:{endpoint_id}"))
    };
    let authority_ref = string_param(&request.params, HTTP_CREDENTIAL_REF_PARAM)
        .map(hash_sensitive_ref_redacted)
        .or_else(|| (!endpoint_id.trim().is_empty()).then(|| hash_redacted(endpoint_id)));
    let timeout_millis = required_u32_param(
        "webhook shared sink",
        &request.params,
        HTTP_TIMEOUT_MS_PARAM,
        u32::MAX,
    )
    .ok()
    .map(u64::from);
    let retry_policy = string_param(&request.params, HTTP_RETRY_POLICY_PARAM);
    let idempotency_key = string_param(&request.params, HTTP_IDEMPOTENCY_KEY_PARAM);
    let facts = SharedSinkPolicyFacts {
        target: SharedSinkTargetFacts {
            kind: SharedSinkTargetKind::HttpWebhook,
            identity: target_identity,
            authority_ref,
        },
        format: SharedSinkFormat::Json,
        write_mode: SharedSinkWriteMode::Append,
        allow_overwrite: false,
        require_idempotency,
        idempotency_key: idempotency_key.map(hash_redacted),
        supports_retry: retry_policy == Some(HTTP_RETRY_BOUNDED),
        timeout_millis,
        transaction_ref: None,
        bounds: SharedSinkBoundsFacts {
            max_rows: request.input.row_count,
            max_bytes: Some(request.input.byte_count),
        },
        accepted_schema_columns: Vec::new(),
        redaction_fields: vec![
            HTTP_ENDPOINT_PARAM.to_string(),
            HTTP_CREDENTIAL_REF_PARAM.to_string(),
        ],
    };
    debug_assert_eq!(facts.target.kind, SharedSinkTargetKind::HttpWebhook);
    debug_assert!(!facts.allow_overwrite);
    ensure_shared_sink_admitted("webhook sink", &facts)
}
