mod selfcheck;

#[cfg(test)]
mod tests;

const REPORT_SCHEMA: &str = "seaglass-cairn-policy-cli-compatibility/v1";
const POLICY_PATH: &str = "cairn-policy/generated/cairn-policy.json";
const DEFAULT_CAIRN_BINARY: &str = "cairn";
const CAIRN_BINARY_ENV: &str = "CAIRN_BIN";
const CHANGE_METADATA_POLICY_FIELD: &str = "\"change_metadata_policy\"";
const MISMATCH_DIAGNOSTIC_MARKER: &str = "policy missing field change_metadata_policy";
const SOURCE_CHECKOUT_MARKERS: &[&str] = &[
    "/home/brittonr/git/OnixResearch/cairn",
    "path:/home/brittonr/git/OnixResearch/cairn",
    "/home/brittonr/git/cairn",
    "path:/home/brittonr/git/cairn",
    "github:onixresearch/cairn",
    "github:OnixResearch/cairn",
];
const LEGACY_POLICY_CLASS: &str = "seaglass-generated-policy-without-change-metadata-policy";
const CURRENT_POLICY_CLASS: &str = "seaglass-generated-policy-with-change-metadata-policy";
const PATH_DEFAULT_BINARY_CLASS: &str = "path-default-cairn";
const SOURCE_CHECKOUT_BINARY_CLASS: &str = "source-checkout-cairn";
const EXPLICIT_UNKNOWN_BINARY_CLASS: &str = "explicit-unknown-cairn";
const PREFLIGHT_STATUS: &str = "preflight-compatible";
const VALIDATION_STATUS: &str = "validation-compatible";
const MISMATCH_STATUS: &str = "cli-policy-mismatch";
const VALIDATION_FAILURE_STATUS: &str = "cairn-validation-failure";
const PREFLIGHT_DIAGNOSTIC: &str =
    "repo policy and selected Cairn binary class are compatible for validation preflight";
const SUCCESS_DIAGNOSTIC: &str =
    "repo-compatible Cairn validation completed without CLI/policy mismatch";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaClass {
    LegacyWithoutChangeMetadataPolicy,
    CurrentWithChangeMetadataPolicy,
}

impl SchemaClass {
    fn as_str(self) -> &'static str {
        match self {
            Self::LegacyWithoutChangeMetadataPolicy => LEGACY_POLICY_CLASS,
            Self::CurrentWithChangeMetadataPolicy => CURRENT_POLICY_CLASS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinarySourceClass {
    PathDefault,
    SourceCheckout,
    ExplicitUnknown,
}

impl BinarySourceClass {
    fn as_str(self) -> &'static str {
        match self {
            Self::PathDefault => PATH_DEFAULT_BINARY_CLASS,
            Self::SourceCheckout => SOURCE_CHECKOUT_BINARY_CLASS,
            Self::ExplicitUnknown => EXPLICIT_UNKNOWN_BINARY_CLASS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatibilityStatus {
    PreflightCompatible,
    ValidationCompatible,
    CliPolicyMismatch,
    CairnValidationFailure,
}

impl CompatibilityStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::PreflightCompatible => PREFLIGHT_STATUS,
            Self::ValidationCompatible => VALIDATION_STATUS,
            Self::CliPolicyMismatch => MISMATCH_STATUS,
            Self::CairnValidationFailure => VALIDATION_FAILURE_STATUS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutcome {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CairnCompatibilityEvidence {
    pub policy_path: String,
    pub policy_schema_class: SchemaClass,
    pub cairn_binary: String,
    pub binary_source_class: BinarySourceClass,
    pub status: CompatibilityStatus,
    pub diagnostic: String,
}

impl CairnCompatibilityEvidence {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "schema_version": REPORT_SCHEMA,
            "policy_path": &self.policy_path,
            "policy_schema_class": self.policy_schema_class.as_str(),
            "cairn_binary": &self.cairn_binary,
            "binary_source_class": self.binary_source_class.as_str(),
            "compatibility_status": self.status.as_str(),
            "diagnostic": &self.diagnostic,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CairnValidationReport {
    pub evidence: CairnCompatibilityEvidence,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CairnPolicyCliCompatibilityError {
    #[error("missing Seaglass Cairn policy at {path}")]
    MissingPolicy { path: String },
    #[error("failed to read {path}: {message}")]
    Read { path: String, message: String },
    #[error("Cairn CLI/policy compatibility mismatch: {diagnostic}")]
    CliPolicyMismatch { diagnostic: String },
    #[error("Cairn validation failed without a CLI/policy mismatch: {diagnostic}")]
    CairnValidationFailure { diagnostic: String },
    #[error("failed to start Cairn binary {binary}: {message}")]
    CommandStart { binary: String, message: String },
}

pub fn classify_schema(policy_text: &str) -> SchemaClass {
    if policy_text.contains(CHANGE_METADATA_POLICY_FIELD) {
        SchemaClass::CurrentWithChangeMetadataPolicy
    } else {
        SchemaClass::LegacyWithoutChangeMetadataPolicy
    }
}

pub fn classify_binary_source(binary: &str) -> BinarySourceClass {
    if binary == DEFAULT_CAIRN_BINARY {
        return BinarySourceClass::PathDefault;
    }
    if SOURCE_CHECKOUT_MARKERS
        .iter()
        .any(|marker| binary.contains(*marker))
    {
        return BinarySourceClass::SourceCheckout;
    }
    BinarySourceClass::ExplicitUnknown
}

pub fn classify(
    policy_schema_class: SchemaClass,
    binary_source_class: BinarySourceClass,
    outcome: Option<&CommandOutcome>,
) -> Result<CompatibilityStatus, CairnPolicyCliCompatibilityError> {
    debug_assert!(!policy_schema_class.as_str().is_empty());
    debug_assert!(!binary_source_class.as_str().is_empty());

    if is_known_mismatch_pair(policy_schema_class, binary_source_class) {
        return Err(CairnPolicyCliCompatibilityError::CliPolicyMismatch {
            diagnostic: mismatch_pair_diagnostic(policy_schema_class, binary_source_class),
        });
    }

    let Some(outcome) = outcome else {
        return Ok(CompatibilityStatus::PreflightCompatible);
    };

    if outcome.success {
        return Ok(CompatibilityStatus::ValidationCompatible);
    }

    let combined_output = format!("{}\n{}", outcome.stdout, outcome.stderr).to_lowercase();
    if combined_output.contains(MISMATCH_DIAGNOSTIC_MARKER) {
        return Err(CairnPolicyCliCompatibilityError::CliPolicyMismatch {
            diagnostic: MISMATCH_DIAGNOSTIC_MARKER.to_owned(),
        });
    }

    Err(CairnPolicyCliCompatibilityError::CairnValidationFailure {
        diagnostic: truncate_diagnostic(&combined_output),
    })
}

pub fn inspect_repo_compatibility(
    repo_root: &std::path::Path,
) -> Result<CairnCompatibilityEvidence, CairnPolicyCliCompatibilityError> {
    let policy_path = repo_root.join(POLICY_PATH);
    let policy_text = read_required_file(&policy_path, POLICY_PATH)?;
    let policy_schema_class = classify_schema(&policy_text);
    let cairn_binary = selected_binary();
    let binary_source_class = classify_binary_source(&cairn_binary);
    let status = classify(policy_schema_class, binary_source_class, None)?;
    Ok(CairnCompatibilityEvidence {
        policy_path: crate::paths::normalize_relative_path(repo_root, &policy_path),
        policy_schema_class,
        cairn_binary,
        binary_source_class,
        status,
        diagnostic: PREFLIGHT_DIAGNOSTIC.to_owned(),
    })
}

pub fn run_repo_compatible_cairn_validate(
    repo_root: &std::path::Path,
) -> Result<CairnValidationReport, CairnPolicyCliCompatibilityError> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(repo_root.components().next().is_some());

    let mut evidence = inspect_repo_compatibility(repo_root)?;
    let output = std::process::Command::new(&evidence.cairn_binary)
        .arg("validate")
        .arg("--root")
        .arg(repo_root)
        .output()
        .map_err(|error| CairnPolicyCliCompatibilityError::CommandStart {
            binary: evidence.cairn_binary.clone(),
            message: error.to_string(),
        })?;
    let outcome = CommandOutcome {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    };
    let status = classify(
        evidence.policy_schema_class,
        evidence.binary_source_class,
        Some(&outcome),
    )?;
    evidence.status = status;
    evidence.diagnostic = SUCCESS_DIAGNOSTIC.to_owned();
    Ok(CairnValidationReport {
        evidence,
        stdout: outcome.stdout,
        stderr: outcome.stderr,
    })
}

pub fn self_test() -> Result<(), CairnPolicyCliCompatibilityError> {
    selfcheck::run()
}

fn selected_binary() -> String {
    std::env::var(CAIRN_BINARY_ENV)
        .ok()
        .filter(|binary| !binary.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_CAIRN_BINARY.to_owned())
}

fn is_known_mismatch_pair(
    policy_schema_class: SchemaClass,
    binary_source_class: BinarySourceClass,
) -> bool {
    policy_schema_class == SchemaClass::LegacyWithoutChangeMetadataPolicy
        && binary_source_class == BinarySourceClass::SourceCheckout
}

fn mismatch_pair_diagnostic(
    policy_schema_class: SchemaClass,
    binary_source_class: BinarySourceClass,
) -> String {
    format!(
        "policy_schema_class={} is not compatible with binary_source_class={}; use repo-compatible `cairn` on PATH or regenerate Seaglass Cairn policy before using the source checkout",
        policy_schema_class.as_str(),
        binary_source_class.as_str()
    )
}

fn truncate_diagnostic(diagnostic: &str) -> String {
    diagnostic.lines().next().unwrap_or_default().to_owned()
}

fn read_required_file(
    path: &std::path::Path,
    display_path: &str,
) -> Result<String, CairnPolicyCliCompatibilityError> {
    if !path.is_file() {
        return Err(CairnPolicyCliCompatibilityError::MissingPolicy {
            path: display_path.to_owned(),
        });
    }
    std::fs::read_to_string(path).map_err(|error| CairnPolicyCliCompatibilityError::Read {
        path: display_path.to_owned(),
        message: error.to_string(),
    })
}
