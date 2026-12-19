//! Pure file and provider artifact digest fact constructors for execution receipts.

type ExecOptions = super::super::ExecutionOptions;
type ArtifactDir = super::super::planner::FileArtifactDirection;
type ArtifactFact = super::super::planner::FileArtifactFact;
type DigestCapture = super::super::artifact_digest::ArtifactDigestCapture;
type DigestPhase = super::super::artifact_digest::ArtifactDigestPhase;
type DigestPolicy = super::super::artifact_digest::ArtifactDigestPolicy;
type DigestRequest<'a> = super::super::artifact_digest::ArtifactDigestRequest<'a>;
type ParsedFormat = seaglass_kernel::pipeline::ParsedFileFormat;

pub(in crate::executor) fn capture_file_artifact_facts(
    pipeline: &crate::schema::Pipeline,
    is_input_data_provided: bool,
    options: &ExecOptions,
) -> Vec<ArtifactFact> {
    let mut artifacts = Vec::with_capacity(2);
    if !is_input_data_provided {
        if let Some(source) = capture_source_artifact_fact(pipeline, options) {
            artifacts.push(source);
        }
    }
    if let Some(sink) = capture_sink_artifact_fact(pipeline) {
        artifacts.push(sink);
    }
    debug_assert!(artifacts.len() <= 2);
    debug_assert!(is_input_data_provided || artifacts.len() <= 2);
    artifacts
}

fn capture_source_artifact_fact(
    pipeline: &crate::schema::Pipeline,
    options: &ExecOptions,
) -> Option<ArtifactFact> {
    let input_file = pipeline.io.input_files().first()?;
    if let Some(rejection) = preserves_tabular_rejection_fact(ArtifactDir::Source, input_file) {
        return Some(rejection);
    }
    let policy = source_artifact_digest_policy(pipeline, options);
    source_file_artifact_fact(input_file, &pipeline.io.input_format, &policy)
}

fn capture_sink_artifact_fact(pipeline: &crate::schema::Pipeline) -> Option<ArtifactFact> {
    let output_file = pipeline.io.output_file()?;
    if let Some(rejection) = preserves_tabular_rejection_fact(ArtifactDir::Sink, output_file) {
        return Some(rejection);
    }
    sink_file_artifact_fact(output_file, &pipeline.io.output_format)
}

/// Bind the verified provider payload hash to the normal deterministic audit receipt.
pub(in crate::executor) fn provider_artifact_fact(
    receipt: &seaglass_registry_model::ExecutionReceipt,
    direction: ArtifactDir,
) -> ArtifactFact {
    debug_assert_ne!(receipt.provider.len(), 0);
    debug_assert_ne!(receipt.operation.len(), 0);
    let mut identity = blake3::Hasher::new();
    identity.update(b"seaglass.provider.endpoint.v1\0");
    identity.update(receipt.provider.as_bytes());
    identity.update(&[0]);
    identity.update(receipt.operation.as_bytes());
    identity.update(&[0]);
    identity.update(receipt.params_hash.as_bytes());
    let digest = receipt.output_data_hash.as_ref();
    ArtifactFact {
        direction,
        format: "parquet".to_string(),
        platform: "host-provider".to_string(),
        artifact_identity: format!("provider:blake3:{}", identity.finalize().to_hex()),
        support_decision: "supported: host-authorized provider payload".to_string(),
        digest_algorithm: digest.map(|_| "blake3-256".to_string()),
        digest_hex: digest.cloned(),
        unavailable_reason: None,
    }
}

fn preserves_tabular_rejection_fact(direction: ArtifactDir, path: &str) -> Option<ArtifactFact> {
    let error = seaglass_data_io::file_formats::ensure_tabular_path_supported(path).err()?;
    let format = std::path::Path::new(path)
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or("preserves")
        .to_ascii_lowercase();
    let identity = receipt_safe_file_artifact_identity(path);
    debug_assert_ne!(format.len(), 0);
    debug_assert_ne!(identity.len(), 0);
    Some(ArtifactFact {
        direction,
        format,
        platform: current_file_artifact_platform().to_string(),
        artifact_identity: identity,
        support_decision: format!("unsupported: {error}"),
        digest_algorithm: None,
        digest_hex: None,
        unavailable_reason: Some(
            "Preserves tabular request was rejected before file or connector I/O".to_string(),
        ),
    })
}

const fn current_file_artifact_platform() -> &'static str {
    #[cfg(not(target_arch = "wasm32"))]
    {
        "native"
    }
    #[cfg(target_arch = "wasm32")]
    {
        "wasm"
    }
}

fn source_file_artifact_fact(
    path: &str,
    format: &ParsedFormat,
    policy: &DigestPolicy,
) -> Option<ArtifactFact> {
    tabular_file_artifact_fact(
        ArtifactDir::Source,
        path,
        format,
        digest_file_artifact(path, DigestPhase::SourcePreRun, policy),
    )
}

fn sink_file_artifact_fact(path: &str, format: &ParsedFormat) -> Option<ArtifactFact> {
    sink_file_artifact_fact_with_digest(
        path,
        format,
        DigestCapture::Unavailable(super::super::PRE_WRITE_SINK_ARTIFACT_REASON.to_string()),
    )
}

pub(in crate::executor) fn published_sink_file_artifact_fact(
    path: &str,
    format: &ParsedFormat,
) -> Option<ArtifactFact> {
    let policy = sink_artifact_digest_policy(path);
    sink_file_artifact_fact_with_digest(
        path,
        format,
        digest_file_artifact(path, DigestPhase::SinkPostPublication, &policy),
    )
}

pub(in crate::executor) fn failed_sink_file_artifact_fact(
    path: &str,
    format: &ParsedFormat,
) -> Option<ArtifactFact> {
    sink_file_artifact_fact_with_digest(
        path,
        format,
        DigestCapture::Unavailable(super::super::FAILED_SINK_ARTIFACT_REASON.to_string()),
    )
}

pub(in crate::executor) fn sink_file_artifact_fact_with_digest(
    path: &str,
    format: &ParsedFormat,
    digest: DigestCapture,
) -> Option<ArtifactFact> {
    tabular_file_artifact_fact(ArtifactDir::Sink, path, format, digest)
}

fn tabular_file_artifact_fact(
    direction: ArtifactDir,
    path: &str,
    format: &ParsedFormat,
    digest: DigestCapture,
) -> Option<ArtifactFact> {
    let data_format =
        super::super::data_loading::DataFormat::from_config_string(format.as_str()).ok()?;
    let tabular_direction = if matches!(direction, ArtifactDir::Source) {
        seaglass_data_io::file_formats::TabularFileDirection::Source
    } else {
        seaglass_data_io::file_formats::TabularFileDirection::Sink
    };
    let boundary =
        super::super::data_loading::tabular_boundary_for_format(&data_format, tabular_direction)?;
    let (digest_algorithm, digest_hex, unavailable_reason) = digest.into_receipt_parts();
    let identity = receipt_safe_file_artifact_identity(path);
    debug_assert_ne!(identity.len(), 0);
    debug_assert_ne!(data_format.as_str().len(), 0);
    Some(ArtifactFact {
        direction,
        format: data_format.as_str().to_ascii_lowercase(),
        platform: format!("{:?}", boundary.platform).to_ascii_lowercase(),
        artifact_identity: identity,
        support_decision: support_decision(&boundary),
        digest_algorithm,
        digest_hex,
        unavailable_reason,
    })
}

pub(in crate::executor) fn receipt_safe_file_artifact_identity(path: &str) -> String {
    if super::super::output_path_policy::RelativeOutputPath::new(std::path::Path::new(path)).is_ok()
        && super::super::audit_receipt::is_receipt_safe_text(path)
    {
        return path.to_string();
    }
    format!("blake3:{}", blake3::hash(path.as_bytes()).to_hex())
}

fn support_decision(boundary: &seaglass_data_io::file_formats::TabularFileBoundary) -> String {
    match boundary.unsupported_reason() {
        Some(reason) => format!("unsupported: {reason}"),
        None => "supported".to_string(),
    }
}

fn digest_file_artifact(path: &str, phase: DigestPhase, policy: &DigestPolicy) -> DigestCapture {
    super::super::artifact_digest::capture_artifact_digest(DigestRequest {
        path: std::path::Path::new(path),
        phase,
        policy,
    })
}

fn source_artifact_digest_policy(
    pipeline: &crate::schema::Pipeline,
    options: &ExecOptions,
) -> DigestPolicy {
    let policy = options.input_load_policy.clone().unwrap_or_else(|| {
        super::super::data_loading::FileLoadPolicy::for_input_files(pipeline.io.input_files())
    });
    DigestPolicy::new(policy)
}

pub(in crate::executor) fn sink_artifact_digest_policy(path: &str) -> DigestPolicy {
    DigestPolicy::new(super::super::data_loading::FileLoadPolicy::for_input_files(
        &[path.to_string()],
    ))
}
