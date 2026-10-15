const HTTP_STATUS_CLASS_DIVISOR: u16 = 100;

struct HttpReceiptFacts<'a> {
    target: &'a HttpWebhookRequestTarget<'a>,
    status: u16,
    response_ref: Option<&'a str>,
    delivery_ref: Option<&'a str>,
    byte_count: u64,
    row_count: Option<u64>,
}

struct HttpShapeHashes {
    shape: String,
    envelope: String,
    contract: String,
    pagination_mode: String,
    page_handle: String,
}

fn http_artifact_ref(target: &HttpWebhookRequestTarget<'_>) -> String {
    format!(
        "http-webhook://template_hash={}/endpoint_hash={}",
        hash_redacted(target.template_id),
        hash_redacted(target.endpoint_id),
    )
}

fn http_shape_hashes(target: &HttpWebhookRequestTarget<'_>) -> HttpShapeHashes {
    let shape = target
        .response_shape
        .map(|value| hash_redacted(value.shape_id))
        .unwrap_or_else(|| "none".to_string());
    let envelope = target
        .response_shape
        .map(|value| hash_redacted(value.envelope))
        .unwrap_or_else(|| "none".to_string());
    let contract = target
        .response_shape
        .map(|value| hash_redacted(value.contract_id))
        .unwrap_or_else(|| "none".to_string());
    let pagination_mode = target
        .response_shape
        .map(|value| hash_redacted(value.pagination.mode))
        .unwrap_or_else(|| "none".to_string());
    let page_handle = target
        .response_shape
        .and_then(|value| value.pagination.page_handle.map(hash_redacted))
        .unwrap_or_else(|| "none".to_string());
    debug_assert!(!shape.is_empty());
    debug_assert!(!envelope.is_empty());
    HttpShapeHashes {
        shape,
        envelope,
        contract,
        pagination_mode,
        page_handle,
    }
}

fn http_receipt_endpoint_ref(facts: HttpReceiptFacts<'_>) -> String {
    let hashes = http_shape_hashes(facts.target);
    let response_hash = facts
        .response_ref
        .map(hash_redacted)
        .unwrap_or_else(|| "none".to_string());
    let delivery_hash = facts
        .delivery_ref
        .map(hash_redacted)
        .unwrap_or_else(|| "none".to_string());
    let rows = facts
        .row_count
        .map(|value| value.to_string())
        .unwrap_or_else(|| "unknown".to_string());
    let receipt = format!(
        "http-webhook;template_hash={};endpoint_hash={};method_hash={};content_type_hash={};retry_hash={};timeout_ms={};status_class={}xx;response_shape_hash={};response_envelope_hash={};response_contract_hash={};pagination_mode_hash={};page_handle_hash={};response_hash={};delivery_hash={};bytes={};rows={}",
        hash_redacted(facts.target.template_id),
        hash_redacted(facts.target.endpoint_id),
        hash_redacted(facts.target.method),
        hash_redacted(facts.target.content_type),
        hash_redacted(facts.target.retry_policy),
        facts.target.timeout_ms,
        facts.status / HTTP_STATUS_CLASS_DIVISOR,
        hashes.shape,
        hashes.envelope,
        hashes.contract,
        hashes.pagination_mode,
        hashes.page_handle,
        response_hash,
        delivery_hash,
        facts.byte_count,
        rows,
    );
    debug_assert!(receipt.starts_with("http-webhook;"));
    debug_assert!(receipt.contains("status_class="));
    receipt
}
