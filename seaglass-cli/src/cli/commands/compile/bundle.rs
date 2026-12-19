//! Deterministic content-addressed bundle model, manifest hashing, and fail-closed verification.

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

/// Stable schema version for compiled pipeline bundle manifests.
pub const BUNDLE_MANIFEST_SCHEMA_VERSION: &str = "seaglass.pipeline-bundle.v1";
/// Required bundled source artifact filename.
pub const PIPELINE_SOURCE_ARTIFACT: &str = "pipeline.ncl";
/// Required canonical compiled plan artifact filename.
pub const CANONICAL_PLAN_ARTIFACT: &str = "plan.canonical.json";
/// Manifest filename inside a compiled bundle directory.
pub const BUNDLE_MANIFEST_FILENAME: &str = "manifest.json";

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

/// Content-addressed digest record for one bundled artifact.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleArtifactDigest {
    pub relative_path: String,
    pub size_bytes: u64,
    pub blake3: String,
}

/// Normalized pipeline schema and connector requirements extracted at compile time.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleRequirements {
    pub input_format: String,
    pub output_format: String,
    #[serde(default = "default_empty_vec")]
    pub required_connectors: Vec<String>,
    pub node_count: u32,
    #[serde(default = "default_empty_vec")]
    pub node_ids: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub transformation_types: Vec<String>,
    pub validation_rule_count: u32,
}

/// Manifest body hashed into `bundle_digest_b3`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleManifestBody {
    pub schema_version: String,
    pub requirements: BundleRequirements,
    #[serde(default = "default_empty_vec")]
    pub artifacts: Vec<BundleArtifactDigest>,
}

/// Sealed compiled bundle manifest written to `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompiledBundleManifest {
    pub schema_version: String,
    pub requirements: BundleRequirements,
    #[serde(default = "default_empty_vec")]
    pub artifacts: Vec<BundleArtifactDigest>,
    pub bundle_digest_b3: String,
}

/// Functional core: compute domain-separated BLAKE3 digest over canonical manifest body.
pub fn compute_bundle_digest(body: &BundleManifestBody) -> Result<String> {
    let canonical = serde_json::to_vec(body).map_err(|err| Error::ExecutionFailure {
        stage: crate::cli::errors::FailedStage::Execution,
        reason: Error::operator_failure_reason(format!("failed to encode bundle body: {err}")),
    })?;
    let mut payload =
        Vec::with_capacity(BUNDLE_MANIFEST_SCHEMA_VERSION.len() + 1 + canonical.len());
    payload.extend_from_slice(BUNDLE_MANIFEST_SCHEMA_VERSION.as_bytes());
    payload.push(b'\n');
    payload.extend_from_slice(&canonical);
    Ok(seaglass_runtime::process_ports::process_port_blake3_hex(
        &payload,
    ))
}

/// Functional core: extract sorted, deduplicated connector and pipeline requirements.
pub fn extract_requirements(spec: &seaglass_kernel::pipeline::PipelineSpec) -> BundleRequirements {
    debug_assert_ne!(spec.io.input_format.as_str(), "");
    debug_assert_ne!(spec.io.output_format.as_str(), "");
    let mut connectors = std::collections::BTreeSet::new();
    for input in spec.io.input_files() {
        connectors.insert(connector_for_target(input));
    }
    if let Some(output) = spec.io.output_file() {
        if !output.trim().is_empty() {
            connectors.insert(connector_for_target(output));
        }
    }
    if let Some(ep) = spec.io.source_endpoint() {
        connectors.insert(format!("provider:{}", ep.provider()));
    }
    if let Some(ep) = spec.io.sink_endpoint() {
        connectors.insert(format!("provider:{}", ep.provider()));
    }
    for ep in spec.io.source_endpoints().values() {
        connectors.insert(format!("provider:{}", ep.provider()));
    }
    for ep in spec.io.sink_endpoints().values() {
        connectors.insert(format!("provider:{}", ep.provider()));
    }
    if connectors.is_empty() {
        connectors.insert("local-file".to_string());
    }

    let mut node_ids = Vec::with_capacity(spec.pipeline.len());
    let mut transform_types = std::collections::BTreeSet::new();
    let mut validation_rules: usize = 0;
    for node in &spec.pipeline {
        node_ids.push(node.id.as_str().to_string());
        validation_rules = validation_rules.saturating_add(node.validations.len());
        for transform in &node.transformations {
            transform_types.insert(transform.type_name.clone());
        }
    }

    BundleRequirements {
        input_format: spec.io.input_format.as_str().to_string(),
        output_format: spec.io.output_format.as_str().to_string(),
        required_connectors: connectors.into_iter().collect(),
        node_count: u32::try_from(spec.pipeline.len()).unwrap_or(u32::MAX),
        node_ids,
        transformation_types: transform_types.into_iter().collect(),
        validation_rule_count: u32::try_from(validation_rules).unwrap_or(u32::MAX),
    }
}

fn connector_for_target(target: &str) -> String {
    const SCHEMES: [(&str, &str); 8] = [
        ("duckdb://", "duckdb"),
        ("sqlite://", "sqlite"),
        ("postgres://", "postgres"),
        ("postgresql://", "postgres"),
        ("mysql://", "mysql"),
        ("s3://", "s3"),
        ("https://", "http-webhook"),
        ("http://", "http-webhook"),
    ];
    let lower = target.trim().to_ascii_lowercase();
    SCHEMES
        .iter()
        .find_map(|(prefix, name)| lower.starts_with(prefix).then(|| (*name).to_string()))
        .unwrap_or_else(|| "local-file".to_string())
}

/// Functional core: fail-closed validation of a relative bundle artifact path.
pub fn validate_artifact_relative_path(relative_path: &str) -> Result<()> {
    debug_assert_ne!(BUNDLE_MANIFEST_FILENAME, "");
    if relative_path.is_empty() || relative_path.contains('\\') || relative_path.contains('\0') {
        return Err(Error::PipelineValidation {
            details: format!("invalid bundle artifact path '{relative_path}'"),
        });
    }
    let path = std::path::Path::new(relative_path);
    if path.is_absolute() {
        return Err(Error::PipelineValidation {
            details: format!("bundle artifact path must be relative: '{relative_path}'"),
        });
    }
    let mut component_count: usize = 0;
    for component in path.components() {
        match component {
            std::path::Component::Normal(_) => {
                component_count = component_count.saturating_add(1);
            }
            _ => {
                return Err(Error::PipelineValidation {
                    details: format!("bundle artifact path traversal rejected: '{relative_path}'"),
                });
            }
        }
    }
    if component_count == 0 {
        return Err(Error::PipelineValidation {
            details: format!("empty bundle artifact path '{relative_path}'"),
        });
    }
    debug_assert!(component_count > 0);
    Ok(())
}

/// Imperative shell: verify a compiled bundle directory fail-closed.
pub fn verify_bundle_dir(bundle_dir: &std::path::Path) -> Result<CompiledBundleManifest> {
    debug_assert_ne!(BUNDLE_MANIFEST_SCHEMA_VERSION, "");
    let dir_meta = std::fs::symlink_metadata(bundle_dir).map_err(|_| Error::InputFileNotFound {
        path: bundle_dir.to_path_buf(),
    })?;
    if dir_meta.file_type().is_symlink() || !dir_meta.is_dir() {
        return Err(Error::PipelineValidation {
            details: format!(
                "bundle path '{}' must be a regular directory (not a symlink)",
                bundle_dir.display()
            ),
        });
    }
    let manifest_path = bundle_dir.join(BUNDLE_MANIFEST_FILENAME);
    let manifest_bytes = read_regular_file_no_symlink(&manifest_path)?;
    let manifest: CompiledBundleManifest =
        serde_json::from_slice(&manifest_bytes).map_err(|err| Error::PipelineValidation {
            details: format!("invalid bundle manifest.json: {err}"),
        })?;
    if manifest.schema_version != BUNDLE_MANIFEST_SCHEMA_VERSION {
        return Err(Error::PipelineValidation {
            details: format!(
                "unsupported bundle schema_version '{}', expected '{BUNDLE_MANIFEST_SCHEMA_VERSION}'",
                manifest.schema_version
            ),
        });
    }
    verify_artifacts(bundle_dir, manifest.artifacts.as_slice())?;
    let expected_digest = compute_bundle_digest(&BundleManifestBody {
        schema_version: manifest.schema_version.clone(),
        requirements: manifest.requirements.clone(),
        artifacts: manifest.artifacts.clone(),
    })?;
    if manifest.bundle_digest_b3 != expected_digest {
        return Err(Error::PipelineValidation {
            details: format!(
                "bundle_digest_b3 mismatch: manifest has '{}', recomputed '{expected_digest}'",
                manifest.bundle_digest_b3
            ),
        });
    }
    debug_assert_eq!(manifest.bundle_digest_b3, expected_digest);
    Ok(manifest)
}

fn verify_artifacts(
    bundle_dir: &std::path::Path,
    artifacts: &[BundleArtifactDigest],
) -> Result<()> {
    debug_assert_ne!(PIPELINE_SOURCE_ARTIFACT, "");
    let mut seen = std::collections::BTreeSet::new();
    for artifact in artifacts {
        validate_artifact_relative_path(&artifact.relative_path)?;
        if !seen.insert(artifact.relative_path.as_str()) {
            return Err(Error::PipelineValidation {
                details: format!("duplicate bundle artifact '{}'", artifact.relative_path),
            });
        }
        let target = bundle_dir.join(&artifact.relative_path);
        let bytes = read_regular_file_no_symlink(&target)?;
        let actual_size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if actual_size != artifact.size_bytes {
            return Err(Error::PipelineValidation {
                details: format!(
                    "bundle artifact '{}' size mismatch: expected {}, found {actual_size}",
                    artifact.relative_path, artifact.size_bytes
                ),
            });
        }
        let actual_digest = seaglass_runtime::process_ports::process_port_blake3_hex(&bytes);
        if actual_digest != artifact.blake3 {
            return Err(Error::PipelineValidation {
                details: format!(
                    "bundle artifact '{}' BLAKE3 digest mismatch: expected '{}', found '{actual_digest}'",
                    artifact.relative_path, artifact.blake3
                ),
            });
        }
        if artifact.relative_path == CANONICAL_PLAN_ARTIFACT {
            let _: seaglass_kernel::pipeline::PipelineSpec = serde_json::from_slice(&bytes)
                .map_err(|err| Error::PipelineValidation {
                    details: format!("bundled plan.canonical.json failed schema parse: {err}"),
                })?;
        }
    }
    if !seen.contains(PIPELINE_SOURCE_ARTIFACT) || !seen.contains(CANONICAL_PLAN_ARTIFACT) {
        return Err(Error::PipelineValidation {
            details: format!(
                "bundle manifest must include both '{PIPELINE_SOURCE_ARTIFACT}' and '{CANONICAL_PLAN_ARTIFACT}'"
            ),
        });
    }
    debug_assert!(seen.len() >= 2);
    Ok(())
}

fn read_regular_file_no_symlink(path: &std::path::Path) -> Result<Vec<u8>> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| Error::PipelineValidation {
        details: format!("missing required bundle file '{}'", path.display()),
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(Error::PipelineValidation {
            details: format!(
                "bundle entry '{}' must be a regular file (symlinks rejected)",
                path.display()
            ),
        });
    }
    std::fs::read(path).map_err(|err| Error::PipelineValidation {
        details: format!("failed to read bundle file '{}': {err}", path.display()),
    })
}
