const HTTP_MAX_IDEMPOTENCY_KEY_BYTES: usize = 128;
const HTTP_RAW_KEY_FRAGMENTS: [&str; 6] =
    ["url", "header", "authorization", "cookie", "body", "token"];
const HTTP_RAW_VALUE_PREFIXES: [&str; 2] = ["http://", "https://"];
const HTTP_RAW_VALUE_FRAGMENTS: [&str; 6] = [
    "authorization:",
    "api_key=",
    "token=",
    "bearer ",
    "password=",
    "connection_string=",
];

struct HttpIdempotencyKey<'a> {
    function: &'a str,
    value: &'a str,
}

fn is_raw_http_key(value: &str) -> bool {
    HTTP_RAW_KEY_FRAGMENTS
        .iter()
        .any(|fragment| value.contains(fragment))
}

fn is_raw_http_value(value: &str) -> bool {
    let has_raw_prefix = HTTP_RAW_VALUE_PREFIXES
        .iter()
        .any(|prefix| value.starts_with(prefix));
    let has_secret_fragment = HTTP_RAW_VALUE_FRAGMENTS
        .iter()
        .any(|fragment| value.contains(fragment));
    has_raw_prefix || has_secret_fragment
}

fn ensure_no_raw_http_params(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<()> {
    for (key, value) in params {
        if is_raw_http_key(&key.to_ascii_lowercase()) {
            return Err(local_endpoint_denied(
                function,
                "raw URL, header, cookie, or body parameters are not accepted",
            ));
        }
        if let AbiValue::String(string) = value {
            if is_raw_http_value(&string.to_ascii_lowercase()) {
                return Err(local_endpoint_denied(
                    function,
                    "raw URL, header, or credential-shaped values are not accepted",
                ));
            }
        }
    }
    Ok(())
}

fn is_valid_http_idempotency_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= HTTP_MAX_IDEMPOTENCY_KEY_BYTES
        && !has_secret_shaped_material(value)
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | ':' | '.')
        })
}

fn validate_http_idempotency_key(key: HttpIdempotencyKey<'_>) -> RegistryResult<()> {
    if is_valid_http_idempotency_key(key.value) {
        return Ok(());
    }
    Err(local_endpoint_denied(
        key.function,
        "HTTP idempotency key must be a bounded opaque token",
    ))
}
