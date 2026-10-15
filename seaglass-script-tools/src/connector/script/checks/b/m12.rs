use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S3LiveEvidence {
    endpoint_url: String,
    key: String,
    prefix: String,
    head_object: serde_json::Value,
    object_bytes: i64,
}

pub fn check_s3_live_smoke(args: &[String]) -> Result<()> {
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));
    debug_assert!(!S3_CONNECTOR_ID.is_empty());

    if handle_s3_live_smoke_early_exit(args)? {
        return Ok(());
    }
    let evidence = s3_live_evidence()?;
    let body = s3_live_smoke_receipt(&evidence)?;
    write_optional(OptionalWrite {
        path_env: "SEAGLASS_S3_LIVE_SMOKE_RECEIPT",
        body: &body,
    })?;
    println!("{body}");
    Ok(())
}

pub fn handle_s3_live_smoke_early_exit(args: &[String]) -> Result<bool> {
    if args.first().map(String::as_str) == Some("--self-test") {
        println!("s3 live smoke self-test passed");
        return Ok(true);
    }
    if std::env::var("SEAGLASS_S3_LIVE_SMOKE").unwrap_or_default() != "1" {
        println!(
            "s3 live smoke skipped: set SEAGLASS_S3_LIVE_SMOKE=1 with host-owned S3 policy to run"
        );
        return Ok(true);
    }
    Ok(false)
}

pub fn s3_live_evidence() -> Result<S3LiveEvidence> {
    debug_assert!(!S3_CONNECTOR_ID.is_empty());
    debug_assert!(!S3_LIVE_ENV_KEYS.is_empty());

    require_env_keys(S3_LIVE_ENV_KEYS)?;
    let endpoint_url = envv("SEAGLASS_S3_ENDPOINT_URL")?;
    validate_s3_endpoint_url(&endpoint_url)?;
    let key = envv("SEAGLASS_S3_KEY")?;
    let prefix = envv("SEAGLASS_S3_ALLOWED_PREFIX")?;
    validate_s3_key_scope(S3KeyScope {
        key: &key,
        prefix: &prefix,
    })?;
    let out = run_s3_head_object(S3HeadObject {
        endpoint_url: &endpoint_url,
        key: &key,
    })?;
    let head_object: serde_json::Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    let object_bytes = head_object["ContentLength"].as_i64().unwrap_or(0);
    Ok(S3LiveEvidence {
        endpoint_url,
        key,
        prefix,
        head_object,
        object_bytes,
    })
}

pub fn validate_s3_endpoint_url(endpoint_url: &str) -> Result<()> {
    let is_https = endpoint_url.starts_with("https://");
    let is_allowed_http = endpoint_url.starts_with("http://")
        && std::env::var("SEAGLASS_S3_ALLOW_HTTP").unwrap_or_default() == "1";
    if is_https || is_allowed_http {
        Ok(())
    } else {
        fail("SEAGLASS_S3_ENDPOINT_URL must be http(s) URL")
    }
}

#[derive(Debug, Clone, Copy)]
pub struct S3KeyScope<'a> {
    key: &'a str,
    prefix: &'a str,
}

pub fn validate_s3_key_scope(scope: S3KeyScope<'_>) -> Result<()> {
    if !scope.key.starts_with(scope.prefix) {
        return fail("SEAGLASS_S3_KEY must stay under SEAGLASS_S3_ALLOWED_PREFIX");
    }
    if has_secret(&envv("SEAGLASS_S3_CREDENTIAL_REF")?) {
        return fail("SEAGLASS_S3_CREDENTIAL_REF must not contain raw credential material");
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub struct S3HeadObject<'a> {
    endpoint_url: &'a str,
    key: &'a str,
}

pub fn run_s3_head_object(request: S3HeadObject<'_>) -> Result<String> {
    run(
        std::process::Command::new("aws")
            .arg("s3api")
            .arg("head-object")
            .arg("--endpoint-url")
            .arg(request.endpoint_url)
            .arg("--region")
            .arg(envv("AWS_REGION")?)
            .arg("--bucket")
            .arg(envv("SEAGLASS_S3_BUCKET")?)
            .arg("--key")
            .arg(request.key)
            .arg("--no-cli-pager")
            .arg("--output")
            .arg("json"),
        "aws s3api head-object",
    )
}

pub fn s3_live_smoke_receipt(evidence: &S3LiveEvidence) -> Result<String> {
    Ok(format!(
        "{{\n  \"connector\": \"s3-object-store\",\n  \"support_status\": \"experimental\",\n  \"live_smoke\": \"default-off-host-gated\",\n  \"status\": \"passed\",\n  \"hash_algorithm\": \"{}\",\n  \"hash_domain\": \"{}\",\n  \"hash_canonicalization\": \"{}\",\n  \"endpoint_hash\": \"{}\",\n  \"region_hash\": \"{}\",\n  \"bucket_hash\": \"{}\",\n  \"prefix_hash\": \"{}\",\n  \"key_hash\": \"{}\",\n  \"credential_ref_hash\": \"{}\",\n  \"etag_hash\": \"{}\",\n  \"version_hash\": \"{}\",\n  \"object_bytes_observed\": {},\n  \"production_support_claim\": false\n}}",
        CONNECTOR_EVIDENCE_HASH_ALGORITHM,
        CONNECTOR_EVIDENCE_HASH_DOMAIN,
        CONNECTOR_EVIDENCE_HASH_CANONICALIZATION,
        connector_evidence_digest_hex(&evidence.endpoint_url),
        connector_evidence_digest_hex(&envv("AWS_REGION")?),
        connector_evidence_digest_hex(&envv("SEAGLASS_S3_BUCKET")?),
        connector_evidence_digest_hex(&evidence.prefix),
        connector_evidence_digest_hex(&evidence.key),
        connector_evidence_digest_hex(&envv("SEAGLASS_S3_CREDENTIAL_REF")?),
        connector_evidence_digest_hex(evidence.head_object["ETag"].as_str().unwrap_or("")),
        connector_evidence_digest_hex(evidence.head_object["VersionId"].as_str().unwrap_or("")),
        evidence.object_bytes
    ))
}
