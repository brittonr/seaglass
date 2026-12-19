const MISSING_EXECUTION_TIMESTAMP: &str = "execution timestamp is required";
const MISSING_EXECUTION_FACTS: &str = "execution facts are required";
const EMPTY_STREAMING_UNKNOWN_REASON: &str = "streaming unknown reason must not be empty";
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
pub(crate) const UNPAIRED_ARTIFACT_DIGEST: &str =
    "file artifact digest algorithm and digest hex must be supplied together";
const MISSING_ARTIFACT_DIGEST_EXPLANATION: &str =
    "file artifact without a digest must include an unavailable reason";

/// Proof-mode request construction errors for runtime-owned options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeterministicExecutionRequestError {
    MissingExecutionTimestamp,
    MissingExecutionFacts,
    MalformedExecutionFacts { reason: String },
}

impl std::fmt::Display for DeterministicExecutionRequestError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingExecutionTimestamp => formatter.write_str(MISSING_EXECUTION_TIMESTAMP),
            Self::MissingExecutionFacts => formatter.write_str(MISSING_EXECUTION_FACTS),
            Self::MalformedExecutionFacts { reason } => {
                write!(formatter, "malformed execution facts: {reason}")
            }
        }
    }
}

impl std::error::Error for DeterministicExecutionRequestError {}

/// Runtime-owned proof-mode options for replay, audit receipts, and cache evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicExecutionRequest {
    execution_timestamp: chrono::DateTime<chrono::Utc>,
    facts: super::first::ExecutionFacts,
    options: super::second::ExecutionOptions,
}

impl DeterministicExecutionRequest {
    pub fn new(
        execution_timestamp: chrono::DateTime<chrono::Utc>,
        facts: super::first::ExecutionFacts,
        options: super::second::ExecutionOptions,
    ) -> Result<Self, DeterministicExecutionRequestError> {
        validate_proof_execution_facts(&facts)?;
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

    pub fn from_options(
        options: super::second::ExecutionOptions,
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

    pub fn execution_timestamp(&self) -> chrono::DateTime<chrono::Utc> {
        self.execution_timestamp
    }

    pub fn facts(&self) -> &super::first::ExecutionFacts {
        &self.facts
    }

    pub fn options(&self) -> &super::second::ExecutionOptions {
        &self.options
    }

    pub fn into_options(self) -> super::second::ExecutionOptions {
        self.options
    }
}

impl From<DeterministicExecutionRequest> for super::second::ExecutionOptions {
    fn from(request: DeterministicExecutionRequest) -> Self {
        request.into_options()
    }
}

struct ProofTextCheck<'a> {
    value: &'a str,
    error: &'static str,
}

fn validate_proof_execution_facts(
    facts: &super::first::ExecutionFacts,
) -> Result<(), DeterministicExecutionRequestError> {
    validate_proof_streaming_estimate(&facts.streaming_chunk_estimate)?;
    validate_proof_unavailable_reason(
        facts.first_input_file_size_unavailable_reason.as_deref(),
        EMPTY_FILE_SIZE_UNAVAILABLE_REASON,
    )?;
    for artifact in &facts.file_artifacts {
        validate_proof_file_artifact(artifact)?;
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "calls str::trim and String allocation on error path, which are not const fn"
    )
)]
fn validate_proof_streaming_estimate(
    estimate: &super::first::StreamingChunkEstimate,
) -> Result<(), DeterministicExecutionRequestError> {
    match estimate {
        super::first::StreamingChunkEstimate::Known { .. } => Ok(()),
        super::first::StreamingChunkEstimate::Unknown { reason } => {
            validate_proof_text(ProofTextCheck {
                value: reason,
                error: EMPTY_STREAMING_UNKNOWN_REASON,
            })
        }
    }
}

fn validate_proof_file_artifact(
    fact: &super::first::FileArtifactFact,
) -> Result<(), DeterministicExecutionRequestError> {
    debug_assert!(!EMPTY_ARTIFACT_FORMAT.is_empty());
    debug_assert!(!EMPTY_ARTIFACT_IDENTITY.is_empty());
    validate_proof_text(ProofTextCheck {
        value: &fact.format,
        error: EMPTY_ARTIFACT_FORMAT,
    })?;
    validate_proof_text(ProofTextCheck {
        value: &fact.platform,
        error: EMPTY_ARTIFACT_PLATFORM,
    })?;
    validate_proof_text(ProofTextCheck {
        value: &fact.artifact_identity,
        error: EMPTY_ARTIFACT_IDENTITY,
    })?;
    validate_proof_text(ProofTextCheck {
        value: &fact.support_decision,
        error: EMPTY_ARTIFACT_SUPPORT_DECISION,
    })?;
    validate_proof_digest_pair(fact)?;
    validate_proof_unavailable_reason(
        fact.unavailable_reason.as_deref(),
        EMPTY_ARTIFACT_UNAVAILABLE_REASON,
    )
}

fn validate_proof_digest_pair(
    fact: &super::first::FileArtifactFact,
) -> Result<(), DeterministicExecutionRequestError> {
    match (fact.digest_algorithm.as_deref(), fact.digest_hex.as_deref()) {
        (Some(algorithm), Some(hex)) => {
            validate_proof_text(ProofTextCheck {
                value: algorithm,
                error: EMPTY_ARTIFACT_DIGEST_ALGORITHM,
            })?;
            validate_proof_text(ProofTextCheck {
                value: hex,
                error: EMPTY_ARTIFACT_DIGEST_HEX,
            })
        }
        (None, None) => {
            require_proof_missing_digest_explanation(fact.unavailable_reason.as_deref())
        }
        (Some(_), None) | (None, Some(_)) => malformed_proof_fact(UNPAIRED_ARTIFACT_DIGEST),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "calls str::trim and String allocation on error path, which are not const fn"
    )
)]
fn require_proof_missing_digest_explanation(
    unavailable_reason: Option<&str>,
) -> Result<(), DeterministicExecutionRequestError> {
    match unavailable_reason {
        Some(reason) => validate_proof_text(ProofTextCheck {
            value: reason,
            error: EMPTY_ARTIFACT_UNAVAILABLE_REASON,
        }),
        None => malformed_proof_fact(MISSING_ARTIFACT_DIGEST_EXPLANATION),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "calls str::trim and String allocation on error path, which are not const fn"
    )
)]
fn validate_proof_unavailable_reason(
    reason: Option<&str>,
    error: &'static str,
) -> Result<(), DeterministicExecutionRequestError> {
    match reason {
        Some(reason) => validate_proof_text(ProofTextCheck {
            value: reason,
            error,
        }),
        None => Ok(()),
    }
}

fn validate_proof_text(
    check: ProofTextCheck<'_>,
) -> Result<(), DeterministicExecutionRequestError> {
    if check.value.trim().is_empty() {
        return malformed_proof_fact(check.error);
    }
    Ok(())
}

fn malformed_proof_fact(reason: &str) -> Result<(), DeterministicExecutionRequestError> {
    Err(
        DeterministicExecutionRequestError::MalformedExecutionFacts {
            reason: reason.to_string(),
        },
    )
}
