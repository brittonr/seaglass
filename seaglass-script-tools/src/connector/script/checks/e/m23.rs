use super::*;

pub fn has_secret(s: &str) -> bool {
    let l = s.to_lowercase();
    [
        "authorization:",
        "api_key=",
        "token=",
        "password=",
        "secret=",
        "set-cookie:",
        "cookie:",
        "bearer ",
        "connection_string=",
        "://",
    ]
    .iter()
    .any(|p| l.contains(p))
}

pub fn has_http_url_secret_material(url: &str) -> bool {
    debug_assert!(url.is_char_boundary(url.len()));
    debug_assert!(url.len() >= url.chars().count());

    let lowered = url.to_lowercase();
    let without_scheme = lowered
        .strip_prefix("https://")
        .or_else(|| lowered.strip_prefix("http://"))
        .unwrap_or(lowered.as_str());
    let authority = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    authority.contains('@')
        || [
            "authorization=",
            "api_key=",
            "apikey=",
            "access_token=",
            "refresh_token=",
            "token=",
            "password=",
            "secret=",
            "set-cookie=",
            "cookie=",
            "bearer%20",
            "connection_string=",
        ]
        .iter()
        .any(|marker| lowered.contains(marker))
}

pub const MAX_SQL_IDENT_LEN: usize = 128;

#[derive(Debug, Clone, Copy)]
pub struct LabeledValue<'a> {
    pub label: &'a str,
    pub value: &'a str,
}

pub fn validate_ident(input: LabeledValue<'_>) -> Result<()> {
    let mut ch = input.value.chars();
    let is_valid_ident = matches!(ch.next(),Some(c) if c=='_'||c.is_ascii_alphabetic())
        && ch.all(|c| c == '_' || c.is_ascii_alphanumeric())
        && input.value.len() <= MAX_SQL_IDENT_LEN;
    if is_valid_ident {
        Ok(())
    } else {
        fail(format!(
            "{} must be a conservative SQL identifier",
            input.label
        ))
    }
}
pub fn no_dsn(input: LabeledValue<'_>) -> Result<()> {
    if input.value.contains("://") || input.value.contains('=') || input.value.contains(';') {
        fail(format!(
            "{} must not be a DSN or connection string",
            input.label
        ))
    } else {
        Ok(())
    }
}
pub const POSTGRES_LIVE_ENV_KEYS: &[&str] = &[
    "PGHOST",
    "PGDATABASE",
    "PGUSER",
    "PGSSLMODE",
    "SEAGLASS_POSTGRES_CREDENTIAL_REF",
    "SEAGLASS_POSTGRES_ALLOWED_SCHEMA",
    "SEAGLASS_POSTGRES_ALLOWED_TABLE",
];
pub const POSTGRES_RUST_ADAPTER_ENV_KEYS: &[&str] = &[
    "PGHOST",
    "PGDATABASE",
    "PGUSER",
    "PGPASSWORD",
    "SEAGLASS_POSTGRES_CREDENTIAL_REF",
    "SEAGLASS_POSTGRES_ALLOWED_SCHEMA",
    "SEAGLASS_POSTGRES_ALLOWED_TABLE",
];
pub const S3_LIVE_ENV_KEYS: &[&str] = &[
    "SEAGLASS_S3_ENDPOINT_URL",
    "AWS_REGION",
    "SEAGLASS_S3_BUCKET",
    "SEAGLASS_S3_ALLOWED_PREFIX",
    "SEAGLASS_S3_KEY",
    "SEAGLASS_S3_CREDENTIAL_REF",
];
pub const HTTP_WEBHOOK_LIVE_ENV_KEYS: &[&str] = &[
    "SEAGLASS_HTTP_WEBHOOK_MODE",
    "SEAGLASS_HTTP_WEBHOOK_TEMPLATE_ID",
    "SEAGLASS_HTTP_WEBHOOK_ENDPOINT_ID",
    "SEAGLASS_HTTP_WEBHOOK_APPROVED_URL",
    "SEAGLASS_HTTP_WEBHOOK_METHOD",
    "SEAGLASS_HTTP_WEBHOOK_CONTENT_TYPE",
    "SEAGLASS_HTTP_WEBHOOK_EXPECT_STATUS",
    "SEAGLASS_HTTP_WEBHOOK_TIMEOUT_SECS",
    "SEAGLASS_HTTP_WEBHOOK_MAX_RESPONSE_BYTES",
    "SEAGLASS_HTTP_WEBHOOK_CREDENTIAL_REF",
];
pub const POSTGRES_RUST_ADAPTER_TARGET_DIR: &str = "/home/brittonr/.cargo-target-io-plugin";

pub fn require_env_keys(keys: &[&str]) -> Result<()> {
    debug_assert!(!keys.is_empty());

    for key in keys {
        envv(key)?;
    }
    Ok(())
}
