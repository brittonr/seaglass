pub type Result<T> = std::result::Result<T, String>;

const FIXTURE_PATH: &str = "docs/fixtures/connector-sink-contracts.ncl";
const READINESS_MATRIX_PATH: &str = "docs/connector-readiness-matrix.md";
const SUPPORT_ARTIFACT_PATH: &str = "docs/fixtures/connector-support-artifacts.json";
const SCHEMA_VERSION: &str = "connector-sink-contracts/v1";
const DEFAULT_LIVE_BEHAVIOR: &str = "default_off";
const ENDPOINT_MODE_SINK: &str = "sink";
const HASH_MARKER: &str = "hash";
const REF_MARKER: &str = "ref";
const LIVE_OPT_IN_PREFIX: &str = "SEAGLASS_";
const LIVE_OPT_IN_MARKER: &str = "LIVE_SMOKE";
const SUPPORT_BUNDLE_SCHEMA: &str = "connector-support-bundle/v1-set";

const REQUIRED_CONNECTOR_IDS: &[&str] = &[
    "local-file",
    "local-duckdb",
    "s3-object-store",
    "http-webhook",
    "postgres-database",
];

const REQUIRED_EVIDENCE_FAMILIES: &[&str] = &[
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

const FORBIDDEN_RAW_MARKERS: &[&str] = &[
    "access_key=",
    "secret_access_key",
    "session_token=",
    "password=",
    "api_key=",
    "authorization:",
    "set-cookie:",
    "postgres://",
    "postgresql://",
    "connection_string=",
];

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct ConnectorSinkContractManifest {
    pub schema_version: String,
    pub default_live_behavior: String,
    pub evidence_families: Vec<String>,
    pub contracts: Vec<ConnectorSinkContract>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct ConnectorSinkContract {
    pub connector_id: String,
    pub display_name: String,
    pub docs: Vec<String>,
    pub readiness_matrix_label: String,
    pub support_bundle_required: bool,
    pub production_supported: bool,
    pub endpoint_mode: String,
    pub authority: AuthorityContract,
    pub target: TargetContract,
    pub formats: Vec<String>,
    pub write_modes: Vec<String>,
    pub idempotency: IdempotencyContract,
    pub retry_timeout: RetryTimeoutContract,
    pub transaction: TransactionContract,
    pub receipt_redaction: Vec<String>,
    pub evidence_families: Vec<String>,
    pub positive_cases: Vec<String>,
    pub negative_cases: Vec<String>,
    pub unsupported_boundaries: Vec<String>,
    pub default_live_network: bool,
    #[serde(default)]
    pub live_opt_in_env: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct AuthorityContract {
    pub required: bool,
    pub refs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct TargetContract {
    pub kind: String,
    pub envelope: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct IdempotencyContract {
    pub required: bool,
    pub receipt_field: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct RetryTimeoutContract {
    pub retry_supported: bool,
    pub timeout_required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct TransactionContract {
    pub supported: bool,
    pub rollback_supported: bool,
}

pub fn check(repo_root: &std::path::Path) -> Result<()> {
    let manifest = load_manifest(repo_root)?;
    let readiness = std::fs::read_to_string(repo_root.join(READINESS_MATRIX_PATH))
        .map_err(|error| format!("could not read {READINESS_MATRIX_PATH}: {error}"))?;
    let support_artifacts = load_support_artifacts(repo_root)?;
    validate(&manifest)?;
    validate_docs_and_readiness(repo_root, &manifest, &readiness, &support_artifacts)?;
    println!("connector sink contracts passed");
    Ok(())
}

pub fn load_manifest(repo_root: &std::path::Path) -> Result<ConnectorSinkContractManifest> {
    seaglass_nickel_eval::evaluate_file::<ConnectorSinkContractManifest>(
        &repo_root.join(FIXTURE_PATH),
    )
    .map_err(|error| format!("could not evaluate {FIXTURE_PATH}: {error}"))
}

pub fn validate(manifest: &ConnectorSinkContractManifest) -> Result<()> {
    validate_manifest_header(manifest)?;
    validate_required_contracts(manifest)?;
    validate_unique_readiness_labels(manifest)?;
    validate_redaction(manifest)?;
    for contract in &manifest.contracts {
        validate_contract(contract, &manifest.evidence_families)?;
    }
    Ok(())
}

fn validate_manifest_header(manifest: &ConnectorSinkContractManifest) -> Result<()> {
    if manifest.schema_version != SCHEMA_VERSION {
        return fail("unexpected connector sink contract schema_version");
    }
    if manifest.default_live_behavior != DEFAULT_LIVE_BEHAVIOR {
        return fail("connector sink contracts must keep default_live_behavior=default_off");
    }
    require_families(
        "manifest",
        &manifest.evidence_families,
        REQUIRED_EVIDENCE_FAMILIES,
    )
}

fn validate_required_contracts(manifest: &ConnectorSinkContractManifest) -> Result<()> {
    for required_id in REQUIRED_CONNECTOR_IDS {
        if !manifest
            .contracts
            .iter()
            .any(|contract| contract.connector_id == *required_id)
        {
            return fail(format!("missing connector sink contract: {required_id}"));
        }
    }
    Ok(())
}

fn validate_unique_readiness_labels(manifest: &ConnectorSinkContractManifest) -> Result<()> {
    let mut owners = std::collections::BTreeMap::new();
    for contract in &manifest.contracts {
        if let Some(existing) = owners.insert(
            contract.readiness_matrix_label.as_str(),
            contract.connector_id.as_str(),
        ) {
            return fail(format!(
                "{} reuses readiness_matrix_label {} from {existing}",
                contract.connector_id, contract.readiness_matrix_label
            ));
        }
    }
    Ok(())
}

fn validate_contract(contract: &ConnectorSinkContract, manifest_families: &[String]) -> Result<()> {
    require_non_empty(&contract.connector_id, "connector_id")?;
    require_non_empty(&contract.display_name, "display_name")?;
    require_non_empty(&contract.target.kind, "target.kind")?;
    require_non_empty(&contract.target.envelope, "target.envelope")?;
    if contract.endpoint_mode != ENDPOINT_MODE_SINK {
        return fail(format!(
            "{} endpoint_mode must be sink",
            contract.connector_id
        ));
    }
    if contract.default_live_network {
        return fail(format!(
            "{} must not enable default live network access",
            contract.connector_id
        ));
    }
    validate_live_opt_in(contract)?;
    validate_authority(contract)?;
    validate_case_families(contract, manifest_families)?;
    validate_receipt_redaction(contract)?;
    Ok(())
}

fn validate_live_opt_in(contract: &ConnectorSinkContract) -> Result<()> {
    let Some(opt_in) = contract.live_opt_in_env.as_deref() else {
        return Ok(());
    };
    if !opt_in.starts_with(LIVE_OPT_IN_PREFIX) || !opt_in.contains(LIVE_OPT_IN_MARKER) {
        return fail(format!(
            "{} live_opt_in_env must be an explicit SEAGLASS_*LIVE_SMOKE* gate",
            contract.connector_id
        ));
    }
    Ok(())
}

fn validate_authority(contract: &ConnectorSinkContract) -> Result<()> {
    if contract.authority.required && contract.authority.refs.is_empty() {
        return fail(format!(
            "{} authority refs are required",
            contract.connector_id
        ));
    }
    for authority_ref in &contract.authority.refs {
        if !authority_ref.contains(HASH_MARKER) && !authority_ref.contains(REF_MARKER) {
            return fail(format!(
                "{} authority ref must be hash/ref-only: {authority_ref}",
                contract.connector_id
            ));
        }
    }
    Ok(())
}

fn validate_case_families(
    contract: &ConnectorSinkContract,
    manifest_families: &[String],
) -> Result<()> {
    require_non_empty_vec(
        &contract.formats,
        &format!("{} formats", contract.connector_id),
    )?;
    require_non_empty_vec(
        &contract.write_modes,
        &format!("{} write_modes", contract.connector_id),
    )?;
    require_non_empty_vec(
        &contract.positive_cases,
        &format!("{} positive_cases", contract.connector_id),
    )?;
    require_non_empty_vec(
        &contract.negative_cases,
        &format!("{} negative_cases", contract.connector_id),
    )?;
    require_non_empty_vec(
        &contract.unsupported_boundaries,
        &format!("{} unsupported_boundaries", contract.connector_id),
    )?;
    require_families(
        &contract.connector_id,
        &contract.evidence_families,
        REQUIRED_EVIDENCE_FAMILIES,
    )?;
    require_families(
        &contract.connector_id,
        &contract.evidence_families,
        &manifest_families
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    )
}

fn validate_receipt_redaction(contract: &ConnectorSinkContract) -> Result<()> {
    require_non_empty_vec(
        &contract.receipt_redaction,
        &format!("{} receipt_redaction", contract.connector_id),
    )?;
    if contract.idempotency.required
        && !contract
            .receipt_redaction
            .iter()
            .any(|field| field.contains("idempotency"))
    {
        return fail(format!(
            "{} requires idempotency but receipt_redaction omits idempotency hash",
            contract.connector_id
        ));
    }
    if contract.transaction.supported
        && !contract
            .receipt_redaction
            .iter()
            .any(|field| field.contains("transaction"))
    {
        return fail(format!(
            "{} supports transactions but receipt_redaction omits transaction hash",
            contract.connector_id
        ));
    }
    Ok(())
}

fn validate_docs_and_readiness(
    repo_root: &std::path::Path,
    manifest: &ConnectorSinkContractManifest,
    readiness: &str,
    support_artifacts: &serde_json::Value,
) -> Result<()> {
    validate_support_artifact_schema(support_artifacts)?;
    for contract in &manifest.contracts {
        validate_contract_docs(repo_root, contract)?;
        validate_readiness_row(contract, readiness)?;
        validate_support_bundle(contract, support_artifacts)?;
    }
    Ok(())
}

fn validate_contract_docs(
    repo_root: &std::path::Path,
    contract: &ConnectorSinkContract,
) -> Result<()> {
    require_non_empty_vec(&contract.docs, &format!("{} docs", contract.connector_id))?;
    for doc in &contract.docs {
        let doc_path = repo_root.join(doc);
        let text = std::fs::read_to_string(&doc_path)
            .map_err(|error| format!("could not read {doc}: {error}"))?;
        if !text.contains(&contract.display_name)
            && !text.contains(&contract.connector_id)
            && !text.contains(&contract.readiness_matrix_label)
        {
            return fail(format!(
                "{} doc {doc} does not mention connector label or id",
                contract.connector_id
            ));
        }
    }
    Ok(())
}

fn validate_readiness_row(contract: &ConnectorSinkContract, readiness: &str) -> Result<()> {
    if !readiness.contains(&contract.readiness_matrix_label) {
        return fail(format!(
            "readiness matrix missing {}",
            contract.readiness_matrix_label
        ));
    }
    for family in &contract.evidence_families {
        if !readiness.contains(family) {
            return fail(format!(
                "readiness matrix missing evidence family {family} for {}",
                contract.connector_id
            ));
        }
    }
    for boundary in &contract.unsupported_boundaries {
        if !readiness.contains(boundary) {
            return fail(format!(
                "readiness matrix missing unsupported boundary {boundary} for {}",
                contract.connector_id
            ));
        }
    }
    Ok(())
}

fn validate_support_artifact_schema(support_artifacts: &serde_json::Value) -> Result<()> {
    if support_artifacts["schema_version"] != SUPPORT_BUNDLE_SCHEMA {
        return fail("unexpected support artifact schema_version");
    }
    Ok(())
}

fn validate_support_bundle(
    contract: &ConnectorSinkContract,
    support_artifacts: &serde_json::Value,
) -> Result<()> {
    if !contract.support_bundle_required {
        return Ok(());
    }
    let bundles = support_artifacts
        .get("bundles")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "support artifacts missing bundles array".to_string())?;
    if !bundles
        .iter()
        .any(|bundle| bundle["connector_id"] == contract.connector_id)
    {
        return fail(format!(
            "{} requires a connector support bundle",
            contract.connector_id
        ));
    }
    Ok(())
}

fn load_support_artifacts(repo_root: &std::path::Path) -> Result<serde_json::Value> {
    let text = std::fs::read_to_string(repo_root.join(SUPPORT_ARTIFACT_PATH))
        .map_err(|error| format!("could not read {SUPPORT_ARTIFACT_PATH}: {error}"))?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

fn validate_redaction(manifest: &ConnectorSinkContractManifest) -> Result<()> {
    let serialized = serde_json::to_string(manifest)
        .map_err(|error| format!("could not serialize connector sink contracts: {error}"))?
        .to_lowercase();
    for marker in FORBIDDEN_RAW_MARKERS {
        if serialized.contains(&marker.to_lowercase()) {
            return fail(format!(
                "connector sink contracts contain forbidden raw authority marker: {marker}"
            ));
        }
    }
    Ok(())
}

fn require_families(label: &str, actual: &[String], required: &[&str]) -> Result<()> {
    for family in required {
        if !actual.iter().any(|actual_family| actual_family == family) {
            return fail(format!("{label} missing evidence family {family}"));
        }
    }
    Ok(())
}

fn require_non_empty(value: &str, label: &str) -> Result<()> {
    if value.trim().is_empty() {
        fail(format!("{label} must be non-empty"))
    } else {
        Ok(())
    }
}

fn require_non_empty_vec(values: &[String], label: &str) -> Result<()> {
    if values.is_empty() || values.iter().any(|value| value.trim().is_empty()) {
        fail(format!("{label} must contain non-empty entries"))
    } else {
        Ok(())
    }
}

fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(message.into())
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
