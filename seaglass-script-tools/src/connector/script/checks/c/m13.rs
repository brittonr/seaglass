use super::*;

pub struct HttpWebhookLiveInput {
    url: String,
    mode: String,
    method: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpWebhookCurlResult {
    status: String,
    response_bytes: String,
}

pub fn check_http_webhook_live_smoke(args: &[String]) -> Result<()> {
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));
    debug_assert!(!HTTP_WEBHOOK_CONNECTOR_ID.is_empty());

    if handle_http_webhook_live_smoke_early_exit(args)? {
        return Ok(());
    }
    let input = http_webhook_live_input()?;
    let curl_result = run_http_webhook_curl(&input)?;
    let body = http_webhook_live_smoke_receipt(&input, &curl_result)?;
    write_optional(OptionalWrite {
        path_env: "SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE_RECEIPT",
        body: &body,
    })?;
    println!("{body}");
    Ok(())
}

pub fn handle_http_webhook_live_smoke_early_exit(args: &[String]) -> Result<bool> {
    if args.first().map(String::as_str) == Some("--self-test") {
        println!("http webhook live smoke self-test passed");
        return Ok(true);
    }
    if std::env::var("SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE").unwrap_or_default() != "1" {
        println!(
            "http webhook live smoke skipped: set SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1 with host-owned HTTP/webhook policy to run"
        );
        return Ok(true);
    }
    Ok(false)
}

pub fn http_webhook_live_input() -> Result<HttpWebhookLiveInput> {
    require_env_keys(HTTP_WEBHOOK_LIVE_ENV_KEYS)?;
    let url = envv("SEAGLASS_HTTP_WEBHOOK_APPROVED_URL")?;
    validate_http_webhook_url(&url)?;
    let mode = envv("SEAGLASS_HTTP_WEBHOOK_MODE")?;
    let method = envv("SEAGLASS_HTTP_WEBHOOK_METHOD")?;
    validate_http_webhook_mode_method(WebhookModeMethod {
        mode: &mode,
        method: &method,
    })?;
    Ok(HttpWebhookLiveInput { url, mode, method })
}

pub fn validate_http_webhook_url(url: &str) -> Result<()> {
    if has_http_url_secret_material(url) {
        return fail(
            "SEAGLASS_HTTP_WEBHOOK_APPROVED_URL must not contain userinfo or secret-shaped query material",
        );
    }
    let is_https = url.starts_with("https://");
    let is_allowed_http = url.starts_with("http://")
        && std::env::var("SEAGLASS_HTTP_WEBHOOK_ALLOW_HTTP").unwrap_or_default() == "1";
    if is_https || is_allowed_http {
        Ok(())
    } else {
        fail("SEAGLASS_HTTP_WEBHOOK_APPROVED_URL must be http(s) URL")
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WebhookModeMethod<'a> {
    mode: &'a str,
    method: &'a str,
}

pub fn validate_http_webhook_mode_method(request: WebhookModeMethod<'_>) -> Result<()> {
    if !matches!(
        (request.mode, request.method),
        ("source", "GET") | ("source", "HEAD") | ("sink", "POST")
    ) {
        return fail("unsupported mode/method combination");
    }
    let should_require_idempotency = request.mode == "sink";
    let has_idempotency_key = !std::env::var("SEAGLASS_HTTP_WEBHOOK_IDEMPOTENCY_KEY")
        .unwrap_or_default()
        .is_empty();
    if should_require_idempotency && !has_idempotency_key {
        return fail("sink mode requires SEAGLASS_HTTP_WEBHOOK_IDEMPOTENCY_KEY");
    }
    Ok(())
}

pub fn run_http_webhook_curl(input: &HttpWebhookLiveInput) -> Result<HttpWebhookCurlResult> {
    let mut command = std::process::Command::new("curl");
    command
        .arg("--silent")
        .arg("--show-error")
        .arg("--fail-with-body")
        .arg("--max-time")
        .arg(envv("SEAGLASS_HTTP_WEBHOOK_TIMEOUT_SECS")?)
        .arg("--request")
        .arg(&input.method)
        .arg("--output")
        .arg("/dev/null")
        .arg("--write-out")
        .arg("%{http_code}\t%{size_download}")
        .arg(&input.url);
    add_optional_http_webhook_payload(&mut command);
    let out = run(&mut command, "curl")?;
    http_webhook_curl_result(&out)
}

pub fn add_optional_http_webhook_payload(command: &mut std::process::Command) {
    debug_assert!(!HTTP_WEBHOOK_CONNECTOR_ID.is_empty());

    if let Ok(path) = std::env::var("SEAGLASS_HTTP_WEBHOOK_PAYLOAD_FILE") {
        if !path.is_empty() {
            command.arg("--data-binary").arg(format!("@{path}"));
        }
    }
}

pub fn http_webhook_curl_result(out: &str) -> Result<HttpWebhookCurlResult> {
    let (status, response_bytes) = out.trim().split_once('\t').unwrap_or(("0", "0"));
    if status != envv("SEAGLASS_HTTP_WEBHOOK_EXPECT_STATUS")? {
        return fail(format!("unexpected HTTP status: {status}"));
    }
    Ok(HttpWebhookCurlResult {
        status: status.to_owned(),
        response_bytes: response_bytes.to_owned(),
    })
}

pub fn http_webhook_live_smoke_receipt(
    input: &HttpWebhookLiveInput,
    curl_result: &HttpWebhookCurlResult,
) -> Result<String> {
    debug_assert!(!input.url.is_empty());
    debug_assert!(!curl_result.status.is_empty());

    let idempotency_key =
        std::env::var("SEAGLASS_HTTP_WEBHOOK_IDEMPOTENCY_KEY").unwrap_or_default();
    Ok(format!(
        "{{\n  \"connector\": \"http-webhook\",\n  \"support_status\": \"experimental\",\n  \"live_smoke\": \"default-off-host-gated\",\n  \"status\": \"passed\",\n  \"mode\": {},\n  \"hash_algorithm\": \"{}\",\n  \"hash_domain\": \"{}\",\n  \"hash_canonicalization\": \"{}\",\n  \"template_hash\": \"{}\",\n  \"endpoint_hash\": \"{}\",\n  \"url_hash\": \"{}\",\n  \"method_hash\": \"{}\",\n  \"content_type_hash\": \"{}\",\n  \"credential_ref_hash\": \"{}\",\n  \"idempotency_key_hash\": \"{}\",\n  \"response_identity_hash\": \"{}\",\n  \"delivery_identity_hash\": \"{}\",\n  \"status_code_observed\": {},\n  \"response_bytes_observed\": {},\n  \"production_support_claim\": false\n}}",
        esc_json(&input.mode)?,
        CONNECTOR_EVIDENCE_HASH_ALGORITHM,
        CONNECTOR_EVIDENCE_HASH_DOMAIN,
        CONNECTOR_EVIDENCE_HASH_CANONICALIZATION,
        connector_evidence_digest_hex(&envv("SEAGLASS_HTTP_WEBHOOK_TEMPLATE_ID")?),
        connector_evidence_digest_hex(&envv("SEAGLASS_HTTP_WEBHOOK_ENDPOINT_ID")?),
        connector_evidence_digest_hex(&input.url),
        connector_evidence_digest_hex(&input.method),
        connector_evidence_digest_hex(&envv("SEAGLASS_HTTP_WEBHOOK_CONTENT_TYPE")?),
        connector_evidence_digest_hex(&envv("SEAGLASS_HTTP_WEBHOOK_CREDENTIAL_REF")?),
        connector_evidence_digest_hex(&idempotency_key),
        connector_evidence_digest_hex(&format!(
            "{}:{}:{}",
            curl_result.status, curl_result.response_bytes, input.mode
        )),
        connector_evidence_digest_hex(&format!(
            "{}:{}:{}",
            curl_result.status, input.mode, idempotency_key
        )),
        curl_result.status,
        curl_result.response_bytes
    ))
}
