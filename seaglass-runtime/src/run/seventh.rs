#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "1:1 lossless DTO conversion between runtime FactSource and engine FactSource"
    )
)]
pub(crate) const fn engine_fact_source(
    source: super::first::FactSource,
) -> seaglass_pipeline::executor::FactSource {
    match source {
        super::first::FactSource::NotSupplied => {
            seaglass_pipeline::executor::FactSource::NotSupplied
        }
        super::first::FactSource::CallerSupplied => {
            seaglass_pipeline::executor::FactSource::CallerSupplied
        }
        super::first::FactSource::CapturedAtShell => {
            seaglass_pipeline::executor::FactSource::CapturedAtShell
        }
    }
}

pub(crate) const fn runtime_fact_source(
    source: seaglass_pipeline::executor::FactSource,
) -> super::first::FactSource {
    match source {
        seaglass_pipeline::executor::FactSource::NotSupplied => {
            super::first::FactSource::NotSupplied
        }
        seaglass_pipeline::executor::FactSource::CallerSupplied => {
            super::first::FactSource::CallerSupplied
        }
        seaglass_pipeline::executor::FactSource::CapturedAtShell => {
            super::first::FactSource::CapturedAtShell
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        tigerstyle::missing_const_fn,
        reason = "1:1 lossless DTO conversion between runtime and engine StreamingChunkEstimate; owns String that cannot drop in const fn"
    )
)]
pub(crate) fn engine_streaming_chunk_estimate(
    estimate: super::first::StreamingChunkEstimate,
) -> seaglass_pipeline::executor::StreamingChunkEstimate {
    match estimate {
        super::first::StreamingChunkEstimate::Known { chunks } => {
            seaglass_pipeline::executor::StreamingChunkEstimate::Known { chunks }
        }
        super::first::StreamingChunkEstimate::Unknown { reason } => {
            seaglass_pipeline::executor::StreamingChunkEstimate::Unknown { reason }
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "StreamingChunkEstimate owns String that cannot drop in const fn"
    )
)]
pub(crate) fn runtime_streaming_chunk_estimate(
    estimate: seaglass_pipeline::executor::StreamingChunkEstimate,
) -> super::first::StreamingChunkEstimate {
    match estimate {
        seaglass_pipeline::executor::StreamingChunkEstimate::Known { chunks } => {
            super::first::StreamingChunkEstimate::Known { chunks }
        }
        seaglass_pipeline::executor::StreamingChunkEstimate::Unknown { reason } => {
            super::first::StreamingChunkEstimate::Unknown { reason }
        }
    }
}

pub(crate) fn engine_streaming_progress_facts(
    facts: super::first::StreamingProgressFacts,
) -> seaglass_pipeline::executor::StreamingProgressFacts {
    seaglass_pipeline::executor::StreamingProgressFacts {
        source_byte_count: facts.source_byte_count,
        row_count: facts.row_count,
        chunk_row_count: facts.chunk_row_count,
        estimate_method: engine_streaming_progress_estimate_method(facts.estimate_method),
        approximate: facts.approximate,
        unknown_reason: facts.unknown_reason,
    }
}

pub(crate) fn runtime_streaming_progress_facts(
    facts: seaglass_pipeline::executor::StreamingProgressFacts,
) -> super::first::StreamingProgressFacts {
    super::first::StreamingProgressFacts {
        source_byte_count: facts.source_byte_count,
        row_count: facts.row_count,
        chunk_row_count: facts.chunk_row_count,
        estimate_method: runtime_streaming_progress_estimate_method(facts.estimate_method),
        approximate: facts.approximate,
        unknown_reason: facts.unknown_reason,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "1:1 lossless DTO conversion between runtime and engine StreamingProgressEstimateMethod"
    )
)]
const fn engine_streaming_progress_estimate_method(
    method: super::first::StreamingProgressEstimateMethod,
) -> seaglass_pipeline::executor::StreamingProgressEstimateMethod {
    match method {
        super::first::StreamingProgressEstimateMethod::NotSupplied => {
            seaglass_pipeline::executor::StreamingProgressEstimateMethod::NotSupplied
        }
        super::first::StreamingProgressEstimateMethod::ByteMetadata => {
            seaglass_pipeline::executor::StreamingProgressEstimateMethod::ByteMetadata
        }
        super::first::StreamingProgressEstimateMethod::RowCount => {
            seaglass_pipeline::executor::StreamingProgressEstimateMethod::RowCount
        }
        super::first::StreamingProgressEstimateMethod::Unknown => {
            seaglass_pipeline::executor::StreamingProgressEstimateMethod::Unknown
        }
    }
}

const fn runtime_streaming_progress_estimate_method(
    method: seaglass_pipeline::executor::StreamingProgressEstimateMethod,
) -> super::first::StreamingProgressEstimateMethod {
    match method {
        seaglass_pipeline::executor::StreamingProgressEstimateMethod::NotSupplied => {
            super::first::StreamingProgressEstimateMethod::NotSupplied
        }
        seaglass_pipeline::executor::StreamingProgressEstimateMethod::ByteMetadata => {
            super::first::StreamingProgressEstimateMethod::ByteMetadata
        }
        seaglass_pipeline::executor::StreamingProgressEstimateMethod::RowCount => {
            super::first::StreamingProgressEstimateMethod::RowCount
        }
        seaglass_pipeline::executor::StreamingProgressEstimateMethod::Unknown => {
            super::first::StreamingProgressEstimateMethod::Unknown
        }
    }
}

pub(crate) fn engine_file_artifact_fact(
    fact: super::first::FileArtifactFact,
) -> seaglass_pipeline::executor::FileArtifactFact {
    seaglass_pipeline::executor::FileArtifactFact {
        direction: engine_file_artifact_direction(fact.direction),
        format: fact.format,
        platform: fact.platform,
        artifact_identity: fact.artifact_identity,
        support_decision: fact.support_decision,
        digest_algorithm: fact.digest_algorithm,
        digest_hex: fact.digest_hex,
        unavailable_reason: fact.unavailable_reason,
    }
}

pub(crate) fn runtime_file_artifact_fact(
    fact: seaglass_pipeline::executor::FileArtifactFact,
) -> super::first::FileArtifactFact {
    super::first::FileArtifactFact {
        direction: runtime_file_artifact_direction(fact.direction),
        format: fact.format,
        platform: fact.platform,
        artifact_identity: fact.artifact_identity,
        support_decision: fact.support_decision,
        digest_algorithm: fact.digest_algorithm,
        digest_hex: fact.digest_hex,
        unavailable_reason: fact.unavailable_reason,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "1:1 lossless DTO conversion between runtime and engine FileArtifactDirection"
    )
)]
const fn engine_file_artifact_direction(
    direction: super::first::FileArtifactDirection,
) -> seaglass_pipeline::executor::FileArtifactDirection {
    match direction {
        super::first::FileArtifactDirection::Source => {
            seaglass_pipeline::executor::FileArtifactDirection::Source
        }
        super::first::FileArtifactDirection::Sink => {
            seaglass_pipeline::executor::FileArtifactDirection::Sink
        }
    }
}

const fn runtime_file_artifact_direction(
    direction: seaglass_pipeline::executor::FileArtifactDirection,
) -> super::first::FileArtifactDirection {
    match direction {
        seaglass_pipeline::executor::FileArtifactDirection::Source => {
            super::first::FileArtifactDirection::Source
        }
        seaglass_pipeline::executor::FileArtifactDirection::Sink => {
            super::first::FileArtifactDirection::Sink
        }
    }
}

pub(crate) fn engine_extension_policy(
    policy: super::first::RuntimeExtensionPolicy,
) -> seaglass_pipeline::executor::RuntimeExtensionPolicy {
    seaglass_pipeline::executor::RuntimeExtensionPolicy {
        steel_scripted_transformations: engine_steel_policy(policy.steel_scripted_transformations),
    }
}

pub(crate) fn runtime_extension_policy(
    policy: seaglass_pipeline::executor::RuntimeExtensionPolicy,
) -> super::first::RuntimeExtensionPolicy {
    super::first::RuntimeExtensionPolicy {
        steel_scripted_transformations: runtime_steel_policy(policy.steel_scripted_transformations),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        tigerstyle::missing_const_fn,
        reason = "1:1 lossless DTO conversion between runtime and engine SteelRuntimePolicy; owns String that cannot drop in const fn"
    )
)]
fn engine_steel_policy(
    policy: super::first::SteelRuntimePolicy,
) -> seaglass_pipeline::executor::SteelRuntimePolicy {
    match policy {
        super::first::SteelRuntimePolicy::Reject => {
            seaglass_pipeline::executor::SteelRuntimePolicy::Reject
        }
        super::first::SteelRuntimePolicy::AllowBuiltInEvaluator { policy_fingerprint } => {
            seaglass_pipeline::executor::SteelRuntimePolicy::AllowBuiltInEvaluator {
                policy_fingerprint,
            }
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "SteelRuntimePolicy owns String that cannot drop in const fn"
    )
)]
fn runtime_steel_policy(
    policy: seaglass_pipeline::executor::SteelRuntimePolicy,
) -> super::first::SteelRuntimePolicy {
    match policy {
        seaglass_pipeline::executor::SteelRuntimePolicy::Reject => {
            super::first::SteelRuntimePolicy::Reject
        }
        seaglass_pipeline::executor::SteelRuntimePolicy::AllowBuiltInEvaluator {
            policy_fingerprint,
        } => super::first::SteelRuntimePolicy::AllowBuiltInEvaluator { policy_fingerprint },
    }
}
