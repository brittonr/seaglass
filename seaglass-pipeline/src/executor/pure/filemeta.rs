//! Shell-captured input file size metadata and sink artifact fact updates.

type ExecError = super::super::ExecutorError;
type ExecOptions = super::super::ExecutionOptions;
type ExecFacts = super::super::planner::ExecutionFacts;
type ArtifactDir = super::super::planner::FileArtifactDirection;
type ArtifactFact = super::super::planner::FileArtifactFact;
type DigestPhase = super::super::artifact_digest::ArtifactDigestPhase;
type DigestRequest<'a> = super::super::artifact_digest::ArtifactDigestRequest<'a>;
type ParsedFormat = seaglass_kernel::pipeline::ParsedFileFormat;

pub(crate) fn capture_execution_facts(
    pipeline: &crate::schema::Pipeline,
    is_input_data_provided: bool,
    options: &ExecOptions,
) -> Result<ExecFacts, ExecError> {
    let mut facts = capture_streaming_file_facts(pipeline, is_input_data_provided, options);
    facts.file_artifacts =
        super::provenance::capture_file_artifact_facts(pipeline, is_input_data_provided, options);
    Ok(facts)
}

pub(super) fn capture_streaming_file_facts(
    pipeline: &crate::schema::Pipeline,
    is_input_data_provided: bool,
    options: &ExecOptions,
) -> ExecFacts {
    if is_input_data_provided || options.enable_streaming || options.streaming_config.is_none() {
        return ExecFacts::default();
    }
    let Some(input_file) = pipeline.io.input_files().first() else {
        return ExecFacts::default();
    };
    if let Err(error) = seaglass_data_io::file_formats::ensure_tabular_path_supported(input_file) {
        return unavailable_input_file_facts_with_reason(error.to_string());
    }
    match std::fs::metadata(input_file) {
        Ok(metadata) => captured_input_file_facts(metadata.len(), options),
        Err(error) => unavailable_input_file_facts(input_file, &error),
    }
}

fn captured_input_file_facts(file_size_bytes: u64, options: &ExecOptions) -> ExecFacts {
    ExecFacts {
        first_input_file_size_bytes: Some(file_size_bytes),
        first_input_file_size_source: super::super::planner::FactSource::CapturedAtShell,
        first_input_file_size_unavailable_reason: None,
        streaming_chunk_estimate: streaming_chunk_estimate(file_size_bytes, options),
        streaming_progress: super::super::planner::StreamingProgressFacts::from_byte_metadata(
            file_size_bytes,
            options
                .streaming_config
                .as_ref()
                .map(|config| config.chunk_size),
        ),
        file_artifacts: Vec::new(),
    }
}

fn unavailable_input_file_facts(input_file: &str, error: &std::io::Error) -> ExecFacts {
    let reason = format!("failed to read metadata for '{input_file}': {error}");
    unavailable_input_file_facts_with_reason(reason)
}

fn unavailable_input_file_facts_with_reason(reason: String) -> ExecFacts {
    ExecFacts {
        first_input_file_size_bytes: None,
        first_input_file_size_source: super::super::planner::FactSource::CapturedAtShell,
        first_input_file_size_unavailable_reason: Some(reason.clone()),
        streaming_chunk_estimate: super::super::planner::StreamingChunkEstimate::Unknown {
            reason: reason.clone(),
        },
        streaming_progress: super::super::planner::StreamingProgressFacts::unknown(reason),
        file_artifacts: Vec::new(),
    }
}

fn streaming_chunk_estimate(
    _file_size_bytes: u64,
    options: &ExecOptions,
) -> super::super::planner::StreamingChunkEstimate {
    if options.streaming_config.is_none() {
        return super::super::planner::StreamingChunkEstimate::Unknown {
            reason: "streaming config not supplied".to_string(),
        };
    }
    super::super::planner::StreamingChunkEstimate::Unknown {
        reason: "input row count not supplied".to_string(),
    }
}

pub(in crate::executor) fn published_sink_artifact_facts(
    pipeline: &crate::schema::Pipeline,
    facts: &ExecFacts,
) -> ExecFacts {
    update_sink_artifact_facts(
        pipeline,
        facts,
        super::provenance::published_sink_file_artifact_fact,
    )
}

pub(in crate::executor) fn staged_source_bounded_sink_artifact_facts(
    pipeline: &crate::schema::Pipeline,
    facts: &ExecFacts,
    staged_path: &std::path::Path,
) -> ExecFacts {
    debug_assert_ne!(staged_path.as_os_str().len(), 0);
    let mut updated = facts.clone();
    let Some(output_file) = pipeline.io.output_file() else {
        return updated;
    };
    let policy = super::provenance::sink_artifact_digest_policy(output_file);
    let digest = super::super::artifact_digest::capture_artifact_digest(DigestRequest {
        path: staged_path,
        phase: DigestPhase::SinkPostPublication,
        policy: &policy,
    });
    if let Some(sink_fact) = super::provenance::sink_file_artifact_fact_with_digest(
        output_file,
        &pipeline.io.output_format,
        digest,
    ) {
        replace_sink_artifact_fact(&mut updated, sink_fact);
    }
    debug_assert_ne!(output_file.len(), 0);
    updated
}

pub(in crate::executor) fn sink_publication_failed_facts(
    pipeline: &crate::schema::Pipeline,
    facts: &ExecFacts,
) -> ExecFacts {
    update_sink_artifact_facts(
        pipeline,
        facts,
        super::provenance::failed_sink_file_artifact_fact,
    )
}

fn update_sink_artifact_facts(
    pipeline: &crate::schema::Pipeline,
    facts: &ExecFacts,
    build_sink_fact: fn(&str, &ParsedFormat) -> Option<ArtifactFact>,
) -> ExecFacts {
    let mut updated = facts.clone();
    let Some(output_file) = pipeline.io.output_file() else {
        return updated;
    };
    let Some(sink_fact) = build_sink_fact(output_file, &pipeline.io.output_format) else {
        return updated;
    };
    replace_sink_artifact_fact(&mut updated, sink_fact);
    updated
}

pub(super) fn replace_sink_artifact_fact(facts: &mut ExecFacts, sink_fact: ArtifactFact) {
    let Some(existing) = facts
        .file_artifacts
        .iter_mut()
        .find(|artifact| artifact.direction == ArtifactDir::Sink)
    else {
        facts.file_artifacts.push(sink_fact);
        return;
    };
    *existing = sink_fact;
}
