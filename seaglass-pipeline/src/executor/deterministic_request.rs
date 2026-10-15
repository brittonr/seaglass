//! Proof-mode execution request validation.
//!
//! The functional core in this module turns caller-supplied semantic facts into a
//! request value that can be executed without reaching for compatibility defaults.

use chrono::{DateTime, Utc};
use polars::prelude::DataFrame;
use thiserror::Error;

use crate::schema::Pipeline;

use super::planner::{
    ExecutionFacts, FileArtifactFact, StreamingChunkEstimate, StreamingProgressEstimateMethod,
    StreamingProgressFacts,
};
use super::{ExecutionOptions, ExecutionResult, ExecutorError};

const MISSING_EXECUTION_TIMESTAMP: &str = "execution timestamp is required";
const MISSING_EXECUTION_FACTS: &str = "execution facts are required";
const EMPTY_STREAMING_UNKNOWN_REASON: &str = "streaming unknown reason must not be empty";
const EMPTY_STREAMING_PROGRESS_UNKNOWN_REASON: &str =
    "streaming progress unknown reason must not be empty";
const EMPTY_FILE_SIZE_UNAVAILABLE_REASON: &str =
    "file size unavailable reason must not be empty when supplied";
const EMPTY_ARTIFACT_FORMAT: &str = "file artifact format must not be empty";
const EMPTY_ARTIFACT_PLATFORM: &str = "file artifact platform must not be empty";
const EMPTY_ARTIFACT_IDENTITY: &str = "file artifact identity must not be empty";
const EMPTY_ARTIFACT_SUPPORT_DECISION: &str = "file artifact support decision must not be empty";
const EMPTY_ARTIFACT_DIGEST_ALGORITHM: &str = "file artifact digest algorithm must not be empty";
const EMPTY_ARTIFACT_DIGEST_HEX: &str = "file artifact digest hex must not be empty";
const EMPTY_ARTIFACT_UNAVAILABLE_REASON: &str =
    "file artifact unavailable reason must not be empty when supplied";
const UNPAIRED_ARTIFACT_DIGEST: &str =
    "file artifact digest algorithm and digest hex must be supplied together";
const MISSING_ARTIFACT_DIGEST_EXPLANATION: &str =
    "file artifact without a digest must include an unavailable reason";

/// Proof-mode request construction errors.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DeterministicExecutionRequestError {
    #[error("{MISSING_EXECUTION_TIMESTAMP}")]
    MissingExecutionTimestamp,
    #[error("{MISSING_EXECUTION_FACTS}")]
    MissingExecutionFacts,
    #[error("malformed execution facts: {reason}")]
    MalformedExecutionFacts { reason: String },
}

/// Explicit proof-mode request for replay, audit receipts, and cache evidence.
#[derive(Debug, Clone)]
pub struct DeterministicExecutionRequest {
    execution_timestamp: DateTime<Utc>,
    facts: ExecutionFacts,
    options: ExecutionOptions,
}

impl DeterministicExecutionRequest {
    /// Build a proof-mode request from separate semantic facts and compatibility options.
    pub fn new(
        execution_timestamp: DateTime<Utc>,
        facts: ExecutionFacts,
        options: ExecutionOptions,
    ) -> Result<Self, DeterministicExecutionRequestError> {
        validate_execution_facts(&facts)?;
        let mut proof_options = options;
        proof_options.execution_timestamp = Some(execution_timestamp);
        proof_options.execution_facts = Some(facts.clone());
        proof_options.require_explicit_execution_timestamp = true;
        Ok(Self {
            execution_timestamp,
            facts,
            options: proof_options,
        })
    }

    /// Promote options that already carry every required proof fact.
    pub fn from_options(
        options: ExecutionOptions,
    ) -> Result<Self, DeterministicExecutionRequestError> {
        let execution_timestamp = options
            .execution_timestamp
            .ok_or(DeterministicExecutionRequestError::MissingExecutionTimestamp)?;
        let facts = options
            .execution_facts
            .clone()
            .ok_or(DeterministicExecutionRequestError::MissingExecutionFacts)?;
        Self::new(execution_timestamp, facts, options)
    }

    pub fn execution_timestamp(&self) -> DateTime<Utc> {
        self.execution_timestamp
    }

    pub fn facts(&self) -> &ExecutionFacts {
        &self.facts
    }

    pub fn options(&self) -> &ExecutionOptions {
        &self.options
    }

    pub fn into_parts(self) -> (ExecutionOptions, ExecutionFacts, DateTime<Utc>) {
        (self.options, self.facts, self.execution_timestamp)
    }
}

/// Imperative shell: execute a pipeline from an already validated proof request.
pub fn execute_pipeline_with_deterministic_request(
    pipeline: &mut Pipeline,
    input_data: Option<DataFrame>,
    request: DeterministicExecutionRequest,
) -> Result<ExecutionResult, ExecutorError> {
    let (options, facts, execution_timestamp) = request.into_parts();
    super::execute_pipeline_with_options_and_facts_at(
        pipeline,
        input_data,
        options,
        facts,
        execution_timestamp,
    )
}

fn validate_execution_facts(
    facts: &ExecutionFacts,
) -> Result<(), DeterministicExecutionRequestError> {
    validate_streaming_chunk_estimate(&facts.streaming_chunk_estimate)?;
    validate_streaming_progress_facts(&facts.streaming_progress)?;
    validate_unavailable_reason(
        facts.first_input_file_size_unavailable_reason.as_deref(),
        EMPTY_FILE_SIZE_UNAVAILABLE_REASON,
    )?;
    for artifact in &facts.file_artifacts {
        validate_file_artifact_fact(artifact)?;
    }
    Ok(())
}

fn validate_streaming_chunk_estimate(
    estimate: &StreamingChunkEstimate,
) -> Result<(), DeterministicExecutionRequestError> {
    match estimate {
        StreamingChunkEstimate::Known { .. } => Ok(()),
        StreamingChunkEstimate::Unknown { reason } => {
            validate_required_text(reason, EMPTY_STREAMING_UNKNOWN_REASON)
        }
    }
}

fn validate_streaming_progress_facts(
    facts: &StreamingProgressFacts,
) -> Result<(), DeterministicExecutionRequestError> {
    match facts.estimate_method {
        StreamingProgressEstimateMethod::NotSupplied | StreamingProgressEstimateMethod::Unknown => {
            let reason = facts.unknown_reason.as_deref().unwrap_or_default();
            validate_required_text(reason, EMPTY_STREAMING_PROGRESS_UNKNOWN_REASON)
        }
        StreamingProgressEstimateMethod::ByteMetadata
        | StreamingProgressEstimateMethod::RowCount => validate_unavailable_reason(
            facts.unknown_reason.as_deref(),
            EMPTY_STREAMING_PROGRESS_UNKNOWN_REASON,
        ),
    }
}

fn validate_file_artifact_fact(
    fact: &FileArtifactFact,
) -> Result<(), DeterministicExecutionRequestError> {
    validate_required_text(&fact.format, EMPTY_ARTIFACT_FORMAT)?;
    validate_required_text(&fact.platform, EMPTY_ARTIFACT_PLATFORM)?;
    validate_required_text(&fact.artifact_identity, EMPTY_ARTIFACT_IDENTITY)?;
    validate_required_text(&fact.support_decision, EMPTY_ARTIFACT_SUPPORT_DECISION)?;
    validate_digest_pair(fact)?;
    validate_unavailable_reason(
        fact.unavailable_reason.as_deref(),
        EMPTY_ARTIFACT_UNAVAILABLE_REASON,
    )
}

fn validate_digest_pair(fact: &FileArtifactFact) -> Result<(), DeterministicExecutionRequestError> {
    match (fact.digest_algorithm.as_deref(), fact.digest_hex.as_deref()) {
        (Some(algorithm), Some(hex)) => {
            validate_required_text(algorithm, EMPTY_ARTIFACT_DIGEST_ALGORITHM)?;
            validate_required_text(hex, EMPTY_ARTIFACT_DIGEST_HEX)
        }
        (None, None) => require_missing_digest_explanation(fact.unavailable_reason.as_deref()),
        _ => malformed_fact(UNPAIRED_ARTIFACT_DIGEST),
    }
}

fn require_missing_digest_explanation(
    unavailable_reason: Option<&str>,
) -> Result<(), DeterministicExecutionRequestError> {
    match unavailable_reason {
        Some(reason) => validate_required_text(reason, EMPTY_ARTIFACT_UNAVAILABLE_REASON),
        None => malformed_fact(MISSING_ARTIFACT_DIGEST_EXPLANATION),
    }
}

fn validate_unavailable_reason(
    reason: Option<&str>,
    error: &str,
) -> Result<(), DeterministicExecutionRequestError> {
    match reason {
        Some(reason) => validate_required_text(reason, error),
        None => Ok(()),
    }
}

fn validate_required_text(
    value: &str,
    error: &str,
) -> Result<(), DeterministicExecutionRequestError> {
    if value.trim().is_empty() {
        return malformed_fact(error);
    }
    Ok(())
}

fn malformed_fact(reason: &str) -> Result<(), DeterministicExecutionRequestError> {
    Err(
        DeterministicExecutionRequestError::MalformedExecutionFacts {
            reason: reason.to_string(),
        },
    )
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;
    use crate::executor::planner::{FactSource, FileArtifactDirection};

    const TEST_YEAR: i32 = 2026;
    const TEST_MONTH: u32 = 5;
    const TEST_DAY: u32 = 5;
    const TEST_HOUR: u32 = 12;
    const TEST_MINUTE: u32 = 30;
    const TEST_SECOND: u32 = 45;
    const TEST_FILE_SIZE_BYTES: u64 = 128;
    const TEST_CHUNK_COUNT: usize = 4;
    const TEST_DIGEST_HEX: &str =
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn deterministic_request_requires_complete_semantic_facts() {
        let facts = complete_facts();
        let request = DeterministicExecutionRequest::new(
            fixed_timestamp(),
            facts.clone(),
            ExecutionOptions::default(),
        )
        .expect("complete proof facts should build a deterministic request");

        assert_eq!(request.execution_timestamp(), fixed_timestamp());
        assert_eq!(request.facts(), &facts);
        assert!(request.options().require_explicit_execution_timestamp);
        assert_eq!(
            request.options().execution_timestamp,
            Some(fixed_timestamp())
        );
        assert_eq!(request.options().execution_facts.as_ref(), Some(&facts));
    }

    #[test]
    fn deterministic_request_from_options_rejects_missing_timestamp() {
        let mut options = ExecutionOptions::default();
        options.execution_facts = Some(complete_facts());

        let error = DeterministicExecutionRequest::from_options(options)
            .expect_err("missing timestamp should fail closed");

        assert_eq!(
            error,
            DeterministicExecutionRequestError::MissingExecutionTimestamp
        );
    }

    #[test]
    fn deterministic_request_from_options_rejects_missing_facts() {
        let mut options = ExecutionOptions::default();
        options.execution_timestamp = Some(fixed_timestamp());

        let error = DeterministicExecutionRequest::from_options(options)
            .expect_err("missing facts should fail closed");

        assert_eq!(
            error,
            DeterministicExecutionRequestError::MissingExecutionFacts
        );
    }

    #[test]
    fn deterministic_request_rejects_malformed_facts() {
        let mut facts = complete_facts();
        facts.streaming_chunk_estimate = StreamingChunkEstimate::Unknown {
            reason: " ".to_string(),
        };

        let error = DeterministicExecutionRequest::new(
            fixed_timestamp(),
            facts,
            ExecutionOptions::default(),
        )
        .expect_err("empty unknown reason should fail closed");

        assert_eq!(
            error,
            DeterministicExecutionRequestError::MalformedExecutionFacts {
                reason: EMPTY_STREAMING_UNKNOWN_REASON.to_string(),
            }
        );
    }

    #[test]
    fn deterministic_request_rejects_missing_streaming_progress_reason() {
        let mut facts = complete_facts();
        facts.streaming_progress = StreamingProgressFacts::unknown("");

        let error = DeterministicExecutionRequest::new(
            fixed_timestamp(),
            facts,
            ExecutionOptions::default(),
        )
        .expect_err("empty streaming progress reason should fail closed");

        assert_eq!(
            error,
            DeterministicExecutionRequestError::MalformedExecutionFacts {
                reason: EMPTY_STREAMING_PROGRESS_UNKNOWN_REASON.to_string(),
            }
        );
    }

    #[test]
    fn deterministic_request_rejects_unknown_streaming_progress_without_reason() {
        let mut facts = complete_facts();
        facts.streaming_progress = StreamingProgressFacts {
            source_byte_count: None,
            row_count: None,
            chunk_row_count: None,
            estimate_method: StreamingProgressEstimateMethod::Unknown,
            approximate: false,
            unknown_reason: None,
        };

        let error = DeterministicExecutionRequest::new(
            fixed_timestamp(),
            facts,
            ExecutionOptions::default(),
        )
        .expect_err("missing streaming progress reason should fail closed");

        assert_eq!(
            error,
            DeterministicExecutionRequestError::MalformedExecutionFacts {
                reason: EMPTY_STREAMING_PROGRESS_UNKNOWN_REASON.to_string(),
            }
        );
    }

    #[test]
    fn deterministic_request_rejects_unpaired_artifact_digest() {
        let mut facts = complete_facts();
        facts.file_artifacts[0].digest_hex = None;

        let error = DeterministicExecutionRequest::new(
            fixed_timestamp(),
            facts,
            ExecutionOptions::default(),
        )
        .expect_err("unpaired artifact digest should fail closed");

        assert_eq!(
            error,
            DeterministicExecutionRequestError::MalformedExecutionFacts {
                reason: UNPAIRED_ARTIFACT_DIGEST.to_string(),
            }
        );
    }

    fn fixed_timestamp() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(
            TEST_YEAR,
            TEST_MONTH,
            TEST_DAY,
            TEST_HOUR,
            TEST_MINUTE,
            TEST_SECOND,
        )
        .single()
        .expect("fixed timestamp should be valid")
    }

    fn complete_facts() -> ExecutionFacts {
        ExecutionFacts {
            first_input_file_size_bytes: Some(TEST_FILE_SIZE_BYTES),
            first_input_file_size_source: FactSource::CallerSupplied,
            first_input_file_size_unavailable_reason: None,
            streaming_chunk_estimate: StreamingChunkEstimate::Known {
                chunks: TEST_CHUNK_COUNT,
            },
            streaming_progress:
                crate::executor::planner::StreamingProgressFacts::from_byte_metadata(
                    TEST_FILE_SIZE_BYTES,
                    None,
                ),
            file_artifacts: vec![FileArtifactFact {
                direction: FileArtifactDirection::Source,
                format: "csv".to_string(),
                platform: "native".to_string(),
                artifact_identity: "fixture.csv".to_string(),
                support_decision: "supported".to_string(),
                digest_algorithm: Some("blake3-256".to_string()),
                digest_hex: Some(TEST_DIGEST_HEX.to_string()),
                unavailable_reason: None,
            }],
        }
    }
}
