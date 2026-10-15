const CONNECTOR_CHECK_SOURCE_LABEL: &str = "split connector live-smoke/readiness sources";
const CONNECTOR_CHECK_SOURCE_PATHS: &[&str] = &[
    "seaglass-script-tools/src/connector/script/checks/b/m11.rs",
    "seaglass-script-tools/src/connector/script/checks/b/m12.rs",
    "seaglass-script-tools/src/connector/script/checks/c/m13.rs",
    "seaglass-script-tools/src/connector/script/checks/c/m15.rs",
    "seaglass-script-tools/src/bin/check-postgres-tpch-live.rs",
    "seaglass-script-tools/src/bin/check-s3-nyc-tlc-live.rs",
];
const MATRIX_DOC_PATH: &str = "docs/connector-readiness-matrix.md";
const POLICY_PATH: &str = "docs/live-external-integration-gates.ncl";
const POSTGRES_ENV: &str = "SEAGLASS_POSTGRES_LIVE_SMOKE=1";
const POSTGRES_ADAPTER_ENV: &str = "SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1";
const S3_ENV: &str = "SEAGLASS_S3_LIVE_SMOKE=1";
const HTTP_WEBHOOK_ENV: &str = "SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1";
const POSTGRES_TPCH_ENV: &str = "SEAGLASS_POSTGRES_TPCH_LIVE=1";
const S3_NYC_TLC_ENV: &str = "SEAGLASS_S3_NYC_TLC_LIVE=1";
const DEFAULT_OFF: &str = "default-off-host-gated";
const PRODUCTION_SUPPORT_FALSE: &str = "\\\"production_support_claim\\\": false";
const CREDENTIAL_HASH: &str = "credential_ref_hash";
const ENDPOINT_HASH: &str = "endpoint_hash";
const REVISION_FIELD: &str = "revision";
const RESULT_FIELD: &str = "result";
const COMMAND_FIELD: &str = "command";
const CONNECTOR_FIELD: &str = "connector";
const REDACTED_EVIDENCE: &str = "redacted_evidence";
const UNSUPPORTED_STATUS: &str = "unsupported_or_skipped_without_support_claim";

const REQUIRED_SOURCE_TOKENS: &[&str] = &[
    POSTGRES_ENV,
    POSTGRES_ADAPTER_ENV,
    S3_ENV,
    HTTP_WEBHOOK_ENV,
    POSTGRES_TPCH_ENV,
    S3_NYC_TLC_ENV,
    DEFAULT_OFF,
    PRODUCTION_SUPPORT_FALSE,
    CREDENTIAL_HASH,
    ENDPOINT_HASH,
];

const REQUIRED_MATRIX_TOKENS: &[&str] = &[
    POSTGRES_ENV,
    POSTGRES_ADAPTER_ENV,
    S3_ENV,
    HTTP_WEBHOOK_ENV,
    POSTGRES_TPCH_ENV,
    S3_NYC_TLC_ENV,
];

const REQUIRED_POLICY_TOKENS: &[&str] = &[
    POSTGRES_ENV,
    POSTGRES_ADAPTER_ENV,
    S3_ENV,
    HTTP_WEBHOOK_ENV,
    POSTGRES_TPCH_ENV,
    S3_NYC_TLC_ENV,
    REDACTED_EVIDENCE,
    UNSUPPORTED_STATUS,
    REVISION_FIELD,
    RESULT_FIELD,
    COMMAND_FIELD,
    CONNECTOR_FIELD,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveExternalIntegrationGateOutcome {
    Valid,
}

#[derive(Debug, thiserror::Error)]
pub enum LiveExternalIntegrationGateError {
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: &'static str,
        source: std::io::Error,
    },
    #[error("live external integration gate missing token in {artifact}: {token}")]
    MissingToken {
        artifact: &'static str,
        token: &'static str,
    },
}

type Result<T> = std::result::Result<T, LiveExternalIntegrationGateError>;

pub fn run_check(repo_root: &std::path::Path) -> Result<LiveExternalIntegrationGateOutcome> {
    let source = read_required_files(repo_root, CONNECTOR_CHECK_SOURCE_PATHS)?;
    let matrix = read_required_file(repo_root, MATRIX_DOC_PATH)?;
    let policy = read_required_file(repo_root, POLICY_PATH)?;

    validate_policy_texts(Texts {
        source: &source,
        matrix: &matrix,
        policy: &policy,
    })?;
    println!(
        "live external integration gates valid: connectors=postgres,postgres-rust-adapter,s3,http-webhook benchmark-profiles=postgres-tpch,s3-nyc-tlc"
    );
    Ok(LiveExternalIntegrationGateOutcome::Valid)
}

fn read_required_files(
    repo_root: &std::path::Path,
    paths: &'static [&'static str],
) -> Result<String> {
    debug_assert!(!paths.is_empty());

    let mut contents = String::new();
    for path in paths {
        contents.push_str(&read_required_file(repo_root, path)?);
        contents.push('\n');
    }
    Ok(contents)
}

fn read_required_file(repo_root: &std::path::Path, path: &'static str) -> Result<String> {
    std::fs::read_to_string(repo_root.join(path))
        .map_err(|source| LiveExternalIntegrationGateError::ReadFile { path, source })
}

struct Texts<'a> {
    source: &'a str,
    matrix: &'a str,
    policy: &'a str,
}

fn validate_policy_texts(texts: Texts<'_>) -> Result<()> {
    debug_assert!(!texts.source.is_empty());
    debug_assert!(!texts.matrix.is_empty());
    debug_assert!(!texts.policy.is_empty());

    require_all_tokens(TokenSet {
        artifact: CONNECTOR_CHECK_SOURCE_LABEL,
        text: texts.source,
        tokens: REQUIRED_SOURCE_TOKENS,
    })?;
    require_all_tokens(TokenSet {
        artifact: MATRIX_DOC_PATH,
        text: texts.matrix,
        tokens: REQUIRED_MATRIX_TOKENS,
    })?;
    require_all_tokens(TokenSet {
        artifact: POLICY_PATH,
        text: texts.policy,
        tokens: REQUIRED_POLICY_TOKENS,
    })
}

struct TokenSet<'a> {
    artifact: &'static str,
    text: &'a str,
    tokens: &'static [&'static str],
}

fn require_all_tokens(set: TokenSet<'_>) -> Result<()> {
    debug_assert!(!set.artifact.is_empty());
    debug_assert!(!set.text.is_empty());
    debug_assert!(!set.tokens.is_empty());

    for token in set.tokens {
        require_token(TokenCheck {
            artifact: set.artifact,
            text: set.text,
            token,
        })?;
    }
    Ok(())
}

struct TokenCheck<'a> {
    artifact: &'static str,
    text: &'a str,
    token: &'static str,
}

fn require_token(check: TokenCheck<'_>) -> Result<()> {
    debug_assert!(!check.artifact.is_empty());
    debug_assert!(!check.text.is_empty());
    debug_assert!(!check.token.is_empty());

    if check.text.contains(check.token) {
        Ok(())
    } else {
        Err(LiveExternalIntegrationGateError::MissingToken {
            artifact: check.artifact,
            token: check.token,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPLETE_SOURCE: &str = r#"
SEAGLASS_POSTGRES_LIVE_SMOKE=1
SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1
SEAGLASS_S3_LIVE_SMOKE=1
SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1
SEAGLASS_POSTGRES_TPCH_LIVE=1
SEAGLASS_S3_NYC_TLC_LIVE=1
default-off-host-gated
\"production_support_claim\": false
credential_ref_hash
endpoint_hash
"#;
    const COMPLETE_MATRIX: &str = r#"
SEAGLASS_POSTGRES_LIVE_SMOKE=1
SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1
SEAGLASS_S3_LIVE_SMOKE=1
SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1
SEAGLASS_POSTGRES_TPCH_LIVE=1
SEAGLASS_S3_NYC_TLC_LIVE=1
"#;
    const COMPLETE_POLICY: &str = r#"
SEAGLASS_POSTGRES_LIVE_SMOKE=1
SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1
SEAGLASS_S3_LIVE_SMOKE=1
SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1
SEAGLASS_POSTGRES_TPCH_LIVE=1
SEAGLASS_S3_NYC_TLC_LIVE=1
redacted_evidence
unsupported_or_skipped_without_support_claim
revision
result
command
connector
"#;

    #[test]
    fn accepts_complete_live_external_policy() -> Result<()> {
        validate_policy_texts(Texts {
            source: COMPLETE_SOURCE,
            matrix: COMPLETE_MATRIX,
            policy: COMPLETE_POLICY,
        })
    }

    #[test]
    fn rejects_missing_env_gate_marker() {
        let source_without_gate = COMPLETE_SOURCE.replace(S3_ENV, "");

        let error = validate_policy_texts(Texts {
            source: &source_without_gate,
            matrix: COMPLETE_MATRIX,
            policy: COMPLETE_POLICY,
        })
        .expect_err("missing env gate must fail");

        assert!(matches!(
            error,
            LiveExternalIntegrationGateError::MissingToken {
                artifact: CONNECTOR_CHECK_SOURCE_LABEL,
                token: S3_ENV,
            }
        ));
    }

    #[test]
    fn rejects_missing_redacted_evidence_metadata() {
        let policy_without_redacted_metadata = COMPLETE_POLICY.replace(REDACTED_EVIDENCE, "");

        let error = validate_policy_texts(Texts {
            source: COMPLETE_SOURCE,
            matrix: COMPLETE_MATRIX,
            policy: &policy_without_redacted_metadata,
        })
        .expect_err("missing redacted evidence metadata must fail");

        assert!(matches!(
            error,
            LiveExternalIntegrationGateError::MissingToken {
                artifact: POLICY_PATH,
                token: REDACTED_EVIDENCE,
            }
        ));
    }
}
