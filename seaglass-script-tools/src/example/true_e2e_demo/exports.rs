use seaglass_content_identity::{
    fingerprint_contract_validated_artifact, ContractValidatedArtifactFingerprintInput,
    DomainSeparatedFingerprint, FingerprintDomain,
};
use serde::Serialize;

pub const DEFAULT_BROWSER_EXPORT_ROOT: &str = ".seaglass-test-tmp/true-e2e-demo-browser-exports";
pub const TRUE_E2E_DEMO_INPUT_PATH: &str = "examples/true-e2e-demo/input.csv";
pub const TRUE_E2E_DEMO_INPUT_SUFFIX: &str = "true-e2e-demo/input.csv";
pub const TRUE_E2E_DEMO_TITLE: &str = "True E2E Demo Readiness";

const CONTRACT_IDENTITY: &str = "examples/true-e2e-demo#browser-export-evidence-v1";
const JSON_EXTENSION: &str = "json";
const NICKEL_EXTENSION: &str = "ncl";
const PARENT_DIR_SEGMENT: &str = "..";
const PATH_SEPARATOR: &str = "/";
const TRUE_E2E_DEMO_FIXTURE_DIR: &str = "examples/true-e2e-demo";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DemoExportFormat {
    Nickel,
    Json,
}

impl DemoExportFormat {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Nickel => "nickel",
            Self::Json => "json",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemoExportArtifact<'a> {
    pub path: &'a str,
    pub content: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemoExportValidationInput<'a> {
    pub artifact_root: &'a str,
    pub artifacts: Vec<DemoExportArtifact<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DemoExportValidationReport {
    pub artifact_root: String,
    pub artifacts: Vec<DemoExportArtifactReport>,
    pub fingerprint: DomainSeparatedFingerprint,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DemoExportArtifactReport {
    pub path: String,
    pub format: DemoExportFormat,
    pub title_present: bool,
    pub fixture_input_present: bool,
    pub fingerprint: DomainSeparatedFingerprint,
}

#[derive(Debug, thiserror::Error)]
pub enum DemoExportError {
    #[error("artifact root must not be empty")]
    EmptyArtifactRoot,
    #[error("at least one export artifact is required")]
    MissingArtifacts,
    #[error("export artifact path must not be empty")]
    EmptyArtifactPath,
    #[error("export artifact content must not be empty: {path}")]
    EmptyArtifactContent { path: String },
    #[error("export artifact must be under artifact root {artifact_root}: {path}")]
    ArtifactOutsideRoot { artifact_root: String, path: String },
    #[error("export artifact path is unsafe for generated browser evidence: {path}")]
    UnsafeArtifactPath { path: String },
    #[error("unsupported export format for artifact: {path}")]
    UnsupportedFormat { path: String },
    #[error("malformed JSON export {path}: {message}")]
    MalformedJson { path: String, message: String },
    #[error("export artifact does not identify the true E2E demo title: {path}")]
    MissingDemoTitle { path: String },
    #[error("export artifact does not identify the true E2E demo input fixture: {path}")]
    MissingFixtureInput { path: String },
    #[error("export fingerprint failed: {0}")]
    Fingerprint(String),
}

pub fn validate_demo_exports(
    input: DemoExportValidationInput<'_>,
) -> Result<DemoExportValidationReport, DemoExportError> {
    validate_root(input.artifact_root)?;
    if input.artifacts.is_empty() {
        return Err(DemoExportError::MissingArtifacts);
    }

    let artifacts = input
        .artifacts
        .iter()
        .map(|artifact| validate_artifact(input.artifact_root, artifact))
        .collect::<Result<Vec<_>, _>>()?;
    let fingerprint = fingerprint_report(input.artifact_root, &artifacts)?;
    Ok(DemoExportValidationReport {
        artifact_root: input.artifact_root.to_owned(),
        artifacts,
        fingerprint,
    })
}

fn validate_root(root: &str) -> Result<(), DemoExportError> {
    if normalize_path(root).is_empty() {
        return Err(DemoExportError::EmptyArtifactRoot);
    }
    Ok(())
}

fn validate_artifact(
    artifact_root: &str,
    artifact: &DemoExportArtifact<'_>,
) -> Result<DemoExportArtifactReport, DemoExportError> {
    let path = normalize_path(artifact.path);
    if path.is_empty() {
        return Err(DemoExportError::EmptyArtifactPath);
    }
    if artifact.content.trim().is_empty() {
        return Err(DemoExportError::EmptyArtifactContent { path });
    }
    if has_parent_dir_segment(&path) || has_parent_dir_segment(artifact_root) {
        return Err(DemoExportError::UnsafeArtifactPath { path });
    }
    if !is_under_path(&path, artifact_root) {
        return Err(DemoExportError::ArtifactOutsideRoot {
            artifact_root: artifact_root.to_owned(),
            path,
        });
    }
    if is_in_checked_in_fixture_dir(&path) {
        return Err(DemoExportError::UnsafeArtifactPath { path });
    }
    let format = format_for_path(&path)?;
    let facts = content_facts(format, artifact.content, &path)?;
    if !facts.title_present {
        return Err(DemoExportError::MissingDemoTitle { path });
    }
    if !facts.fixture_input_present {
        return Err(DemoExportError::MissingFixtureInput { path });
    }
    let fingerprint = fingerprint_artifact(format, artifact.content)?;
    Ok(DemoExportArtifactReport {
        path,
        format,
        title_present: facts.title_present,
        fixture_input_present: facts.fixture_input_present,
        fingerprint,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ContentFacts {
    title_present: bool,
    fixture_input_present: bool,
}

fn content_facts(
    format: DemoExportFormat,
    content: &str,
    path: &str,
) -> Result<ContentFacts, DemoExportError> {
    match format {
        DemoExportFormat::Nickel => Ok(text_content_facts(content)),
        DemoExportFormat::Json => json_content_facts(content, path),
    }
}

fn text_content_facts(content: &str) -> ContentFacts {
    ContentFacts {
        title_present: content.contains(TRUE_E2E_DEMO_TITLE),
        fixture_input_present: content.contains(TRUE_E2E_DEMO_INPUT_PATH)
            || content.contains(TRUE_E2E_DEMO_INPUT_SUFFIX),
    }
}

fn json_content_facts(content: &str, path: &str) -> Result<ContentFacts, DemoExportError> {
    let value: serde_json::Value =
        serde_json::from_str(content).map_err(|error| DemoExportError::MalformedJson {
            path: path.to_owned(),
            message: error.to_string(),
        })?;
    Ok(ContentFacts {
        title_present: json_contains_string(&value, TRUE_E2E_DEMO_TITLE),
        fixture_input_present: json_contains_string(&value, TRUE_E2E_DEMO_INPUT_PATH)
            || json_contains_string(&value, TRUE_E2E_DEMO_INPUT_SUFFIX),
    })
}

fn json_contains_string(value: &serde_json::Value, needle: &str) -> bool {
    match value {
        serde_json::Value::String(text) => text.contains(needle),
        serde_json::Value::Array(values) => values
            .iter()
            .any(|value| json_contains_string(value, needle)),
        serde_json::Value::Object(map) => map
            .values()
            .any(|value| json_contains_string(value, needle)),
        _ => false,
    }
}

fn format_for_path(path: &str) -> Result<DemoExportFormat, DemoExportError> {
    match path.rsplit('.').next() {
        Some(NICKEL_EXTENSION) => Ok(DemoExportFormat::Nickel),
        Some(JSON_EXTENSION) => Ok(DemoExportFormat::Json),
        _ => Err(DemoExportError::UnsupportedFormat {
            path: path.to_owned(),
        }),
    }
}

fn normalize_path(path: &str) -> String {
    path.trim()
        .replace('\\', PATH_SEPARATOR)
        .trim_end_matches(PATH_SEPARATOR)
        .to_owned()
}

fn is_under_path(path: &str, root: &str) -> bool {
    let path = normalize_path(path);
    let root = normalize_path(root);
    path == root || path.starts_with(&format!("{root}{PATH_SEPARATOR}"))
}

fn is_in_checked_in_fixture_dir(path: &str) -> bool {
    let path = normalize_path(path);
    path == TRUE_E2E_DEMO_FIXTURE_DIR
        || path.starts_with(&format!("{TRUE_E2E_DEMO_FIXTURE_DIR}{PATH_SEPARATOR}"))
        || path.contains(&format!(
            "{PATH_SEPARATOR}{TRUE_E2E_DEMO_FIXTURE_DIR}{PATH_SEPARATOR}"
        ))
}

fn has_parent_dir_segment(path: &str) -> bool {
    normalize_path(path)
        .split(PATH_SEPARATOR)
        .any(|segment| segment == PARENT_DIR_SEGMENT)
}

fn fingerprint_artifact(
    format: DemoExportFormat,
    content: &str,
) -> Result<DomainSeparatedFingerprint, DemoExportError> {
    let material = serde_json::json!({
        "format": format.label(),
        "title": TRUE_E2E_DEMO_TITLE,
        "fixture_input": TRUE_E2E_DEMO_INPUT_PATH,
        "content": content,
    });
    let canonical = serde_json::to_vec(&material)
        .map_err(|error| DemoExportError::Fingerprint(error.to_string()))?;
    fingerprint_contract_validated_artifact(ContractValidatedArtifactFingerprintInput {
        contract_identity: CONTRACT_IDENTITY,
        domain: FingerprintDomain::ContractValidatedArtifact,
        canonical_bytes: &canonical,
    })
    .map_err(|error| DemoExportError::Fingerprint(error.to_string()))
}

fn fingerprint_report(
    artifact_root: &str,
    artifacts: &[DemoExportArtifactReport],
) -> Result<DomainSeparatedFingerprint, DemoExportError> {
    let material = serde_json::json!({
        "artifact_root": artifact_root,
        "artifacts": artifacts,
    });
    let canonical = serde_json::to_vec(&material)
        .map_err(|error| DemoExportError::Fingerprint(error.to_string()))?;
    fingerprint_contract_validated_artifact(ContractValidatedArtifactFingerprintInput {
        contract_identity: CONTRACT_IDENTITY,
        domain: FingerprintDomain::ContractValidatedArtifact,
        canonical_bytes: &canonical,
    })
    .map_err(|error| DemoExportError::Fingerprint(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = DEFAULT_BROWSER_EXPORT_ROOT;
    const NICKEL_PATH: &str = ".seaglass-test-tmp/true-e2e-demo-browser-exports/demo.ncl";
    const EXPECTED_EXPORT_COUNT: usize = 2;
    const JSON_PATH: &str = ".seaglass-test-tmp/true-e2e-demo-browser-exports/demo.json";
    const UNSAFE_PATH: &str = "examples/true-e2e-demo/demo.ncl";
    const NICKEL_CONTENT: &str = r#"{
      metadata.description = "True E2E Demo Readiness",
      io.input_files = ["examples/true-e2e-demo/input.csv"],
    }"#;
    const JSON_CONTENT: &str = r#"{
      "metadata": {"description": "True E2E Demo Readiness"},
      "io": {"input_files": ["examples/true-e2e-demo/input.csv"]}
    }"#;

    #[test]
    fn validates_nickel_and_json_exports() {
        let report = validate_demo_exports(DemoExportValidationInput {
            artifact_root: ROOT,
            artifacts: vec![
                DemoExportArtifact {
                    path: NICKEL_PATH,
                    content: NICKEL_CONTENT,
                },
                DemoExportArtifact {
                    path: JSON_PATH,
                    content: JSON_CONTENT,
                },
            ],
        })
        .expect("exports validate");

        assert_eq!(report.artifacts.len(), EXPECTED_EXPORT_COUNT);
        assert_eq!(report.artifacts[0].format, DemoExportFormat::Nickel);
        assert_eq!(report.artifacts[1].format, DemoExportFormat::Json);
        assert_eq!(report.fingerprint.algorithm, "blake3-256");
    }

    #[test]
    fn rejects_missing_export_artifacts() {
        let error = validate_demo_exports(DemoExportValidationInput {
            artifact_root: ROOT,
            artifacts: Vec::new(),
        })
        .expect_err("missing artifacts fail");

        assert!(matches!(error, DemoExportError::MissingArtifacts));
    }

    #[test]
    fn rejects_malformed_json_export() {
        let error = validate_demo_exports(DemoExportValidationInput {
            artifact_root: ROOT,
            artifacts: vec![DemoExportArtifact {
                path: JSON_PATH,
                content: "not-json",
            }],
        })
        .expect_err("malformed json fails");

        assert!(matches!(error, DemoExportError::MalformedJson { .. }));
    }

    #[test]
    fn rejects_wrong_fixture_identity() {
        let error = validate_demo_exports(DemoExportValidationInput {
            artifact_root: ROOT,
            artifacts: vec![DemoExportArtifact {
                path: NICKEL_PATH,
                content: "{ metadata.description = \"Other\" }",
            }],
        })
        .expect_err("wrong fixture fails");

        assert!(matches!(error, DemoExportError::MissingDemoTitle { .. }));
    }

    #[test]
    fn rejects_missing_fixture_input() {
        let error = validate_demo_exports(DemoExportValidationInput {
            artifact_root: ROOT,
            artifacts: vec![DemoExportArtifact {
                path: NICKEL_PATH,
                content: "{ metadata.description = \"True E2E Demo Readiness\" }",
            }],
        })
        .expect_err("missing input fails");

        assert!(matches!(error, DemoExportError::MissingFixtureInput { .. }));
    }

    #[test]
    fn rejects_unsupported_export_format() {
        let error = validate_demo_exports(DemoExportValidationInput {
            artifact_root: ROOT,
            artifacts: vec![DemoExportArtifact {
                path: ".seaglass-test-tmp/true-e2e-demo-browser-exports/demo.txt",
                content: NICKEL_CONTENT,
            }],
        })
        .expect_err("unsupported format fails");

        assert!(matches!(error, DemoExportError::UnsupportedFormat { .. }));
    }

    #[test]
    fn rejects_export_outside_artifact_root() {
        let error = validate_demo_exports(DemoExportValidationInput {
            artifact_root: ROOT,
            artifacts: vec![DemoExportArtifact {
                path: "target/demo.ncl",
                content: NICKEL_CONTENT,
            }],
        })
        .expect_err("outside root fails");

        assert!(matches!(error, DemoExportError::ArtifactOutsideRoot { .. }));
    }

    #[test]
    fn rejects_unsafe_fixture_directory_path() {
        let error = validate_demo_exports(DemoExportValidationInput {
            artifact_root: "examples",
            artifacts: vec![DemoExportArtifact {
                path: UNSAFE_PATH,
                content: NICKEL_CONTENT,
            }],
        })
        .expect_err("unsafe fixture path fails");

        assert!(matches!(error, DemoExportError::UnsafeArtifactPath { .. }));
    }

    #[test]
    fn rejects_parent_directory_path_segments() {
        let error = validate_demo_exports(DemoExportValidationInput {
            artifact_root: ROOT,
            artifacts: vec![DemoExportArtifact {
                path: ".seaglass-test-tmp/true-e2e-demo-browser-exports/../demo.ncl",
                content: NICKEL_CONTENT,
            }],
        })
        .expect_err("parent directory path fails");

        assert!(matches!(error, DemoExportError::UnsafeArtifactPath { .. }));
    }
}
