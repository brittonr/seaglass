//! Pure streaming sink lifecycle plans.
//!
//! r[impl pipeline-execution.streaming-io-capability-boundary]
//! r[impl pipeline-execution.streaming-io-port-boundary]
//! r[verify pipeline-execution.streaming-io-capability-boundary.scenario.inventory]
//! r[impl pipeline-execution.streaming-io-capability-boundary.scenario.capability-plan]

use crate::executor::output_path_policy::RelativeOutputPath;
use crate::executor::ExecutorError;

/// A streaming sink cannot replace an existing output, so it must not borrow the native
/// sink's "pass --overwrite" wording: `--overwrite` is refused for streaming runs.
pub(crate) const STREAMING_EXISTING_OUTPUT_REASON: &str =
    "a streaming sink cannot replace an existing output; remove the file first (a missing \
     output is created without --overwrite)";
const TARGET_METADATA_FACT: &str = "streaming sink target metadata";
const TEMP_METADATA_FACT: &str = "streaming sink temp metadata";
const PROGRESS_FACT: &str = "streaming sink progress";

/// Explicit availability for facts consumed by streaming I/O planning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamingIoFact<T> {
    Known(T),
    Unknown { reason: String },
    Unavailable { reason: String },
}

impl<T> StreamingIoFact<T> {
    pub fn known(value: T) -> Self {
        Self::Known(value)
    }

    pub fn unknown(reason: impl Into<String>) -> Self {
        Self::Unknown {
            reason: reason.into(),
        }
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable {
            reason: reason.into(),
        }
    }
}

/// Progress fact for the selected streaming sink path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamingSinkProgressFact {
    NotRequested,
}

/// Explicit shell-captured facts for streaming sink file lifecycle planning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingSinkLifecycleFacts {
    pub target_exists: StreamingIoFact<bool>,
    pub temp_exists: StreamingIoFact<bool>,
    pub progress: StreamingIoFact<StreamingSinkProgressFact>,
}

impl StreamingSinkLifecycleFacts {
    pub fn not_requested_with_known_paths(target_exists: bool, temp_exists: bool) -> Self {
        Self {
            target_exists: StreamingIoFact::known(target_exists),
            temp_exists: StreamingIoFact::known(temp_exists),
            progress: StreamingIoFact::known(StreamingSinkProgressFact::NotRequested),
        }
    }
}

/// Pure request to plan opening a temporary streaming sink artifact.
#[derive(Debug, Clone)]
pub struct StreamingSinkOpenRequest<'a> {
    pub target_path: &'a RelativeOutputPath,
    pub temp_path: &'a RelativeOutputPath,
    pub allow_overwrite: bool,
    pub facts: StreamingSinkLifecycleFacts,
}

/// Pure plan for opening a temporary streaming sink artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingSinkOpenPlan<'a> {
    pub target_path: &'a RelativeOutputPath,
    pub temp_path: &'a RelativeOutputPath,
    pub allow_overwrite: bool,
    pub progress: StreamingSinkProgressFact,
}

/// Pure request to plan committing a temporary streaming sink artifact.
#[derive(Debug, Clone)]
pub struct StreamingSinkCommitRequest<'a> {
    pub target_path: &'a RelativeOutputPath,
    pub temp_path: &'a RelativeOutputPath,
    pub allow_overwrite: bool,
    pub facts: StreamingSinkLifecycleFacts,
}

/// Pure plan for committing a temporary streaming sink artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingSinkCommitPlan<'a> {
    pub target_path: &'a RelativeOutputPath,
    pub temp_path: &'a RelativeOutputPath,
    pub allow_overwrite: bool,
    pub progress: StreamingSinkProgressFact,
}

/// Pure request to plan cleanup for a temporary streaming sink artifact.
#[derive(Debug, Clone)]
pub struct StreamingSinkCleanupRequest<'a> {
    pub temp_path: &'a RelativeOutputPath,
    pub temp_exists: StreamingIoFact<bool>,
}

/// Pure plan for cleanup of a temporary streaming sink artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingSinkCleanupPlan<'a> {
    pub temp_path: &'a RelativeOutputPath,
    pub remove_temp: bool,
}

pub fn plan_streaming_sink_open(
    request: StreamingSinkOpenRequest<'_>,
) -> Result<StreamingSinkOpenPlan<'_>, ExecutorError> {
    let target_exists = require_known_fact(request.facts.target_exists, TARGET_METADATA_FACT)?;
    let temp_exists = require_known_fact(request.facts.temp_exists, TEMP_METADATA_FACT)?;
    let progress = require_known_fact(request.facts.progress, PROGRESS_FACT)?;
    reject_existing_temp(request.temp_path, temp_exists)?;
    reject_overwrite_denial(request.target_path, target_exists, request.allow_overwrite)?;

    Ok(StreamingSinkOpenPlan {
        target_path: request.target_path,
        temp_path: request.temp_path,
        allow_overwrite: request.allow_overwrite,
        progress,
    })
}

pub fn plan_streaming_sink_commit(
    request: StreamingSinkCommitRequest<'_>,
) -> Result<StreamingSinkCommitPlan<'_>, ExecutorError> {
    let target_exists = require_known_fact(request.facts.target_exists, TARGET_METADATA_FACT)?;
    let temp_exists = require_known_fact(request.facts.temp_exists, TEMP_METADATA_FACT)?;
    let progress = require_known_fact(request.facts.progress, PROGRESS_FACT)?;
    reject_missing_temp(temp_exists)?;
    reject_overwrite_denial(request.target_path, target_exists, request.allow_overwrite)?;

    Ok(StreamingSinkCommitPlan {
        target_path: request.target_path,
        temp_path: request.temp_path,
        allow_overwrite: request.allow_overwrite,
        progress,
    })
}

pub fn plan_streaming_sink_cleanup(
    request: StreamingSinkCleanupRequest<'_>,
) -> Result<StreamingSinkCleanupPlan<'_>, ExecutorError> {
    let temp_exists = require_known_fact(request.temp_exists, TEMP_METADATA_FACT)?;
    Ok(StreamingSinkCleanupPlan {
        temp_path: request.temp_path,
        remove_temp: temp_exists,
    })
}

fn require_known_fact<T>(fact: StreamingIoFact<T>, fact_name: &str) -> Result<T, ExecutorError> {
    match fact {
        StreamingIoFact::Known(value) => Ok(value),
        StreamingIoFact::Unknown { reason } => Err(ExecutorError::Configuration(format!(
            "{fact_name} fact is unknown: {reason}"
        ))),
        StreamingIoFact::Unavailable { reason } => Err(ExecutorError::IoError(format!(
            "{fact_name} fact is unavailable: {reason}"
        ))),
    }
}

fn reject_existing_temp(
    temp_path: &RelativeOutputPath,
    temp_exists: bool,
) -> Result<(), ExecutorError> {
    if temp_exists {
        return Err(ExecutorError::OutputPathRejected {
            path: temp_path.as_path().to_path_buf(),
            reason: "streaming sink temp output already exists".to_string(),
        });
    }
    Ok(())
}

fn reject_missing_temp(temp_exists: bool) -> Result<(), ExecutorError> {
    if !temp_exists {
        return Err(ExecutorError::IoError(
            "streaming sink temp output is missing before commit".to_string(),
        ));
    }
    Ok(())
}

fn reject_overwrite_denial(
    target_path: &RelativeOutputPath,
    target_exists: bool,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    if target_exists && !allow_overwrite {
        return Err(ExecutorError::OutputPathRejected {
            path: target_path.as_path().to_path_buf(),
            reason: STREAMING_EXISTING_OUTPUT_REASON.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(name: &str) -> RelativeOutputPath {
        RelativeOutputPath::new(name).expect("test path should be valid relative output")
    }

    fn known_facts(target_exists: bool, temp_exists: bool) -> StreamingSinkLifecycleFacts {
        StreamingSinkLifecycleFacts::not_requested_with_known_paths(target_exists, temp_exists)
    }

    #[test]
    fn path_authority_rejects_traversal_before_sink_plan() {
        let error = RelativeOutputPath::new("../escape.csv")
            .expect_err("traversal path should fail before sink planning");

        assert!(matches!(error, ExecutorError::OutputPathRejected { .. }));
    }

    #[test]
    fn open_plan_rejects_existing_stage() {
        let target = path("target/tmp/sink-plan-open.csv");
        let temp = path("target/tmp/sink-plan-open.csv.tmp");
        let error = plan_streaming_sink_open(StreamingSinkOpenRequest {
            target_path: &target,
            temp_path: &temp,
            allow_overwrite: false,
            facts: known_facts(false, true),
        })
        .expect_err("existing stage must not be claimed by a new sink");

        assert!(
            matches!(error, ExecutorError::OutputPathRejected { path, reason }
            if path == temp.as_path() && reason.contains("already exists"))
        );
    }

    #[test]
    fn commit_plan_accepts_known_existing_temp() {
        let target = path("target/tmp/sink-plan-commit.csv");
        let temp = path("target/tmp/sink-plan-commit.csv.tmp");
        let plan = plan_streaming_sink_commit(StreamingSinkCommitRequest {
            target_path: &target,
            temp_path: &temp,
            allow_overwrite: false,
            facts: known_facts(false, true),
        })
        .expect("known committed temp should plan commit");

        assert_eq!(plan.target_path, &target);
        assert_eq!(plan.temp_path, &temp);
        assert!(!plan.allow_overwrite);
        assert_eq!(plan.progress, StreamingSinkProgressFact::NotRequested);
    }

    #[test]
    fn cleanup_plan_skips_missing_temp() {
        let temp = path("target/tmp/sink-plan-cleanup.csv.tmp");
        let plan = plan_streaming_sink_cleanup(StreamingSinkCleanupRequest {
            temp_path: &temp,
            temp_exists: StreamingIoFact::known(false),
        })
        .expect("known absent temp should plan no cleanup effect");

        assert_eq!(plan.temp_path, &temp);
        assert!(!plan.remove_temp);
    }

    #[test]
    fn open_plan_rejects_existing_target_without_overwrite() {
        let target = path("target/tmp/sink-plan-existing.csv");
        let temp = path("target/tmp/sink-plan-existing.csv.tmp");
        let error = plan_streaming_sink_open(StreamingSinkOpenRequest {
            target_path: &target,
            temp_path: &temp,
            allow_overwrite: false,
            facts: known_facts(true, false),
        })
        .expect_err("existing target should require overwrite authority");

        assert!(matches!(error, ExecutorError::OutputPathRejected { .. }));
    }

    #[test]
    fn commit_plan_rejects_missing_temp() {
        let target = path("target/tmp/sink-plan-missing-temp.csv");
        let temp = path("target/tmp/sink-plan-missing-temp.csv.tmp");
        let error = plan_streaming_sink_commit(StreamingSinkCommitRequest {
            target_path: &target,
            temp_path: &temp,
            allow_overwrite: false,
            facts: known_facts(false, false),
        })
        .expect_err("missing temp should fail closed");

        assert!(matches!(error, ExecutorError::IoError(message) if message.contains("missing")));
    }

    #[test]
    fn open_plan_rejects_unknown_metadata_fact() {
        let target = path("target/tmp/sink-plan-unknown.csv");
        let temp = path("target/tmp/sink-plan-unknown.csv.tmp");
        let error = plan_streaming_sink_open(StreamingSinkOpenRequest {
            target_path: &target,
            temp_path: &temp,
            allow_overwrite: false,
            facts: StreamingSinkLifecycleFacts {
                target_exists: StreamingIoFact::unknown("metadata probe was not supplied"),
                temp_exists: StreamingIoFact::known(false),
                progress: StreamingIoFact::known(StreamingSinkProgressFact::NotRequested),
            },
        })
        .expect_err("unknown metadata should fail closed");

        assert!(
            matches!(error, ExecutorError::Configuration(message) if message.contains("unknown"))
        );
    }

    #[test]
    fn open_plan_rejects_unavailable_progress_fact() {
        let target = path("target/tmp/sink-plan-progress.csv");
        let temp = path("target/tmp/sink-plan-progress.csv.tmp");
        let error = plan_streaming_sink_open(StreamingSinkOpenRequest {
            target_path: &target,
            temp_path: &temp,
            allow_overwrite: false,
            facts: StreamingSinkLifecycleFacts {
                target_exists: StreamingIoFact::known(false),
                temp_exists: StreamingIoFact::known(false),
                progress: StreamingIoFact::unavailable("progress adapter failed"),
            },
        })
        .expect_err("unavailable progress should fail closed");

        assert!(matches!(error, ExecutorError::IoError(message) if message.contains("progress")));
    }
}
