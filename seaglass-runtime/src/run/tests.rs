mod cases;

use chrono::TimeZone;

pub(super) const CACHE_DIR: &str = "target/runtime-cache";
pub(super) const CACHE_SIZE_MB: u64 = 16;
pub(super) const CACHE_EXPIRATION_SECONDS: u64 = 60;
pub(super) const STREAMING_CHUNK_SIZE: u32 = 128;
pub(super) const STREAMING_THRESHOLD_MB: u64 = 8;
pub(super) const STREAMING_CHUNK_MEMORY_MB: u64 = 32;
pub(super) const PARALLEL_THREADS: u32 = 2;
pub(super) const PARALLEL_NODE_THRESHOLD: u32 = 3;
pub(super) const FILE_READ_LIMIT_BYTES: u64 = 4096;
pub(super) const POLICY_FINGERPRINT: &str = "runtime-policy-v1";
pub(super) const MAX_OUTPUT_ROWS_FIXTURE: usize = 2_000_000;
const PROOF_YEAR: i32 = 2026;
const PROOF_MONTH: u32 = 5;
const PROOF_DAY: u32 = 5;
const PROOF_HOUR: u32 = 12;
const PROOF_MINUTE: u32 = 30;
const PROOF_SECOND: u32 = 45;
const PROOF_FILE_SIZE_BYTES: u64 = 128;
const PROOF_CHUNK_COUNT: usize = 4;
const PROOF_DIGEST_HEX: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

#[test]
fn deterministic_request_builds_complete_proof_options() {
    let facts = complete_proof_facts();
    let request = super::third::DeterministicExecutionRequest::new(
        proof_timestamp(),
        facts.clone(),
        super::second::ExecutionOptions::new(),
    )
    .expect("complete runtime proof request should build");

    assert_eq!(request.execution_timestamp(), proof_timestamp());
    assert_eq!(request.facts(), &facts);
    assert!(request.options().require_explicit_execution_timestamp);
    assert_eq!(
        request.options().execution_timestamp,
        Some(proof_timestamp())
    );
    assert_eq!(request.options().execution_facts.as_ref(), Some(&facts));
}

#[test]
fn deterministic_request_rejects_missing_timestamp() {
    let mut options = super::second::ExecutionOptions::new();
    options.execution_facts = Some(complete_proof_facts());

    let error = super::third::DeterministicExecutionRequest::from_options(options)
        .expect_err("missing timestamp should fail closed");

    assert_eq!(
        error,
        super::third::DeterministicExecutionRequestError::MissingExecutionTimestamp
    );
}

#[test]
fn deterministic_request_rejects_missing_facts() {
    let mut options = super::second::ExecutionOptions::new();
    options.execution_timestamp = Some(proof_timestamp());

    let error = super::third::DeterministicExecutionRequest::from_options(options)
        .expect_err("missing facts should fail closed");

    assert_eq!(
        error,
        super::third::DeterministicExecutionRequestError::MissingExecutionFacts
    );
}

#[test]
fn deterministic_request_rejects_malformed_facts() {
    let mut facts = complete_proof_facts();
    facts.file_artifacts[0].digest_algorithm = None;

    let error = super::third::DeterministicExecutionRequest::new(
        proof_timestamp(),
        facts,
        super::second::ExecutionOptions::new(),
    )
    .expect_err("unpaired artifact digest should fail closed");

    assert_eq!(
        error,
        super::third::DeterministicExecutionRequestError::MalformedExecutionFacts {
            reason: super::third::UNPAIRED_ARTIFACT_DIGEST.to_string(),
        }
    );
}

pub(super) fn proof_timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc
        .with_ymd_and_hms(
            PROOF_YEAR,
            PROOF_MONTH,
            PROOF_DAY,
            PROOF_HOUR,
            PROOF_MINUTE,
            PROOF_SECOND,
        )
        .single()
        .expect("fixed proof timestamp should be valid")
}

pub(super) fn complete_proof_facts() -> super::first::ExecutionFacts {
    super::first::ExecutionFacts {
        first_input_file_size_bytes: Some(PROOF_FILE_SIZE_BYTES),
        first_input_file_size_source: super::first::FactSource::CallerSupplied,
        first_input_file_size_unavailable_reason: None,
        streaming_chunk_estimate: super::first::StreamingChunkEstimate::Known {
            chunks: PROOF_CHUNK_COUNT,
        },
        streaming_progress: super::first::StreamingProgressFacts {
            source_byte_count: Some(PROOF_FILE_SIZE_BYTES),
            row_count: None,
            chunk_row_count: None,
            estimate_method: super::first::StreamingProgressEstimateMethod::ByteMetadata,
            approximate: true,
            unknown_reason: Some("input row count not supplied".to_string()),
        },
        file_artifacts: vec![super::first::FileArtifactFact {
            direction: super::first::FileArtifactDirection::Source,
            format: "csv".to_string(),
            platform: "native".to_string(),
            artifact_identity: "runtime-fixture.csv".to_string(),
            support_decision: "supported".to_string(),
            digest_algorithm: Some("blake3-256".to_string()),
            digest_hex: Some(PROOF_DIGEST_HEX.to_string()),
            unavailable_reason: None,
        }],
    }
}
