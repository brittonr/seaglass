pub const S3_CONNECTOR_ID: &str = "s3-object-store";
pub const S3_SUPPORT_TRANSITION_CHANGE: &str = "promote-s3-object-store-to-production";
pub const HTTP_WEBHOOK_CONNECTOR_ID: &str = "http-webhook";
pub const HTTP_WEBHOOK_SUPPORT_TRANSITION_CHANGE: &str = "promote-http-webhook-to-production";
pub const POSTGRES_CONNECTOR_ID: &str = "postgres-database";
pub const POSTGRES_SUPPORT_TRANSITION_CHANGE: &str = "promote-postgres-database-to-production";
pub const SQLITE_CONNECTOR_ID: &str = "sqlite-local";
pub const MYSQL_CONNECTOR_ID: &str = "mysql-database";
pub const ACCEPTED_CHECKER_STATUS: &str = "accepted";
pub const PUBLIC_PRODUCTION_UNSUPPORTED_STATUS: &str = "unsupported-fail-closed";
pub const REPO_ROOT_SEARCH_DEPTH: usize = 16;
pub const CONNECTOR_EVIDENCE_HASH_ALGORITHM: &str = seaglass_content_identity::BLAKE3_256_ALGORITHM;
pub const CONNECTOR_EVIDENCE_HASH_DOMAIN: &str =
    seaglass_content_identity::FingerprintDomain::ConnectorEvidence.as_str();
pub const CONNECTOR_EVIDENCE_HASH_CANONICALIZATION: &str =
    seaglass_content_identity::CANONICAL_BYTES_CANONICALIZATION;
pub const DEFAULT_POSTGRES_PORT: &str = "5432";

pub type Result<T> = std::result::Result<T, String>;

pub fn repo_root() -> std::path::PathBuf {
    let start = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let mut dir = start.clone();
    for _ in 0..REPO_ROOT_SEARCH_DEPTH {
        if dir.join("Cargo.toml").exists() && dir.join("scripts").exists() {
            return dir;
        }
        if !dir.pop() {
            return start;
        }
    }
    start
}
pub fn read(p: impl AsRef<std::path::Path>) -> Result<String> {
    std::fs::read_to_string(&p).map_err(|e| format!("could not read {}: {e}", p.as_ref().display()))
}
pub fn lower_file(root: &std::path::Path, p: &str) -> Result<String> {
    Ok(read(root.join(p))?.to_lowercase())
}
pub fn fail<T>(s: impl Into<String>) -> Result<T> {
    Err(s.into())
}
#[derive(Debug, Clone, Copy)]
pub struct MarkerProbe<'a> {
    pub text: &'a str,
    pub marker: &'a str,
    pub context: &'a str,
}

pub fn req(probe: MarkerProbe<'_>) -> Result<()> {
    if probe.text.contains(&probe.marker.to_lowercase()) {
        Ok(())
    } else {
        fail(format!(
            "missing {} marker: {}",
            probe.context, probe.marker
        ))
    }
}
pub fn forbid(probe: MarkerProbe<'_>) -> Result<()> {
    if probe.text.contains(&probe.marker.to_lowercase()) {
        fail(format!(
            "{} contains forbidden marker: {}",
            probe.context, probe.marker
        ))
    } else {
        Ok(())
    }
}
pub fn envv(k: &str) -> Result<String> {
    std::env::var(k)
        .ok()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("missing required environment variable {k}"))
}
// r[impl common-infrastructure.connector-evidence-blake3]
// r[impl common-infrastructure.connector-evidence-blake3.scenario.canonical-digest]
// r[impl common-infrastructure.connector-evidence-blake3.scenario.algorithm-label]
// r[impl common-infrastructure.connector-evidence-blake3.scenario.no-process]
pub fn connector_evidence_digest(s: &str) -> seaglass_content_identity::ContentDigest {
    debug_assert!(s.is_char_boundary(s.len()));

    seaglass_content_identity::fingerprint_canonical_bytes(
        seaglass_content_identity::FingerprintDomain::ConnectorEvidence,
        s.as_bytes(),
    )
}

pub fn connector_evidence_digest_hex(s: &str) -> String {
    connector_evidence_digest(s).digest
}

pub fn verify_connector_evidence_digest(
    s: &str,
    fingerprint: &seaglass_content_identity::ContentDigest,
) -> std::result::Result<(), seaglass_content_identity::FingerprintVerificationError> {
    seaglass_content_identity::verify_canonical_bytes_fingerprint(
        seaglass_content_identity::FingerprintDomain::ConnectorEvidence,
        s.as_bytes(),
        fingerprint,
    )
}
pub fn esc_json(s: &str) -> Result<String> {
    serde_json::to_string(s).map_err(|e| format!("could not escape JSON string: {e}"))
}
#[derive(Debug, Clone, Copy)]
pub struct OptionalWrite<'a> {
    pub path_env: &'a str,
    pub body: &'a str,
}

pub fn write_optional(request: OptionalWrite<'_>) -> Result<()> {
    if let Ok(p) = std::env::var(request.path_env) {
        if !p.is_empty() {
            std::fs::write(&p, request.body).map_err(|e| format!("write {p}: {e}"))?;
        }
    }
    Ok(())
}
pub fn run(cmd: &mut std::process::Command, desc: &str) -> Result<String> {
    let out = cmd
        .output()
        .map_err(|e| format!("{desc} failed to start: {e}"))?;
    if !out.status.success() {
        return fail(format!(
            "{desc} failed with status {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
pub fn nickel_export(root: &std::path::Path, fixture: &str) -> Result<serde_json::Value> {
    debug_assert!(!root.as_os_str().is_empty());
    debug_assert!(!fixture.is_empty());

    let path = root.join(fixture);
    let out = if std::process::Command::new("nickel")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
    {
        run(
            std::process::Command::new("nickel")
                .arg("export")
                .arg("--format")
                .arg("json")
                .arg(path),
            "nickel export",
        )?
    } else {
        run(
            std::process::Command::new("nix")
                .arg("run")
                .arg("nixpkgs#nickel")
                .arg("--")
                .arg("export")
                .arg("--format")
                .arg("json")
                .arg(path),
            "nix nickel export",
        )?
    };
    serde_json::from_str(&out).map_err(|e| format!("parse nickel JSON: {e}"))
}
pub fn obj<'a>(
    v: &'a serde_json::Value,
    k: &str,
) -> Result<&'a serde_json::Map<String, serde_json::Value>> {
    v.get(k)
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| format!("missing object {k}"))
}
pub fn strv<'a>(v: &'a serde_json::Value, k: &str) -> Result<&'a str> {
    v.get(k)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("missing string {k}"))
}
pub fn boolv(v: &serde_json::Value, k: &str) -> bool {
    v.get(k)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}
pub fn boolm(v: &serde_json::Map<String, serde_json::Value>, k: &str) -> bool {
    v.get(k)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}
pub const REQ: [&str; 9] = [
    "schema-discovery",
    "credential-handling",
    "network-policy",
    "retry-timeout-idempotency",
    "incremental-read-semantics",
    "write-transaction-semantics",
    "receipt-redaction",
    "observability",
    "negative-fail-closed",
];

pub fn support_transition_change(connector_id: &str) -> Option<&'static str> {
    match connector_id {
        S3_CONNECTOR_ID => Some(S3_SUPPORT_TRANSITION_CHANGE),
        HTTP_WEBHOOK_CONNECTOR_ID => Some(HTTP_WEBHOOK_SUPPORT_TRANSITION_CHANGE),
        POSTGRES_CONNECTOR_ID => Some(POSTGRES_SUPPORT_TRANSITION_CHANGE),
        _ => None,
    }
}
