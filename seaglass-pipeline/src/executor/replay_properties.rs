//! Test-only replay property helpers for proof-grade deterministic surfaces.
//!
//! Functional core: build canonical replay evidence and compare semantic fields.
//! The test shell constructs pipelines and executes already validated requests.

use chrono::{DateTime, TimeZone, Utc};
use polars::prelude::{df, DataFrame};

use crate::schema::{Node, Pipeline};

use super::audit_receipt::{AuditDigest, ExecutionReceipt};
use super::{
    execute_pipeline_with_deterministic_request, DecisionDiagnostic, DeterministicExecutionRequest,
    DeterministicExecutionRequestError, ExecutionFacts, ExecutionOptions, ExecutionResult,
    ExecutorError,
};

const TEST_TIMESTAMP_YEAR: i32 = 2026;
const TEST_TIMESTAMP_MONTH: u32 = 5;
const TEST_TIMESTAMP_DAY: u32 = 3;
const TEST_TIMESTAMP_HOUR: u32 = 4;
const TEST_TIMESTAMP_MINUTE: u32 = 5;
const TEST_TIMESTAMP_SECOND: u32 = 6;
const FIRST_INPUT_VALUE: i64 = 1;
const SECOND_INPUT_VALUE: i64 = 2;
const CHANGED_INPUT_VALUE: i64 = 99;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CanonicalReplayEvidence {
    output_digest: AuditDigest,
    receipt: ExecutionReceipt,
    diagnostics: Vec<CanonicalDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CanonicalDiagnostic {
    code: String,
    field: String,
    message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ReplayEquivalenceError {
    OutputDigest {
        expected: AuditDigest,
        actual: AuditDigest,
    },
    Receipt,
    Diagnostics,
}

#[derive(Debug, Clone)]
pub(crate) struct ReplayFixture {
    timestamp: DateTime<Utc>,
    facts: ExecutionFacts,
    options: ExecutionOptions,
    input: DataFrame,
}

impl ReplayFixture {
    fn request(&self) -> Result<DeterministicExecutionRequest, DeterministicExecutionRequestError> {
        DeterministicExecutionRequest::new(self.timestamp, self.facts.clone(), self.options.clone())
    }
}

pub(crate) fn canonical_replay_evidence(result: &ExecutionResult) -> CanonicalReplayEvidence {
    CanonicalReplayEvidence {
        output_digest: result.receipt.output_digest.clone(),
        receipt: result.receipt.clone(),
        diagnostics: canonical_diagnostics(&result.decision_report.diagnostics),
    }
}

pub(crate) fn assert_replay_equivalent(
    expected: &CanonicalReplayEvidence,
    actual: &CanonicalReplayEvidence,
) -> Result<(), ReplayEquivalenceError> {
    if expected.output_digest != actual.output_digest {
        return Err(ReplayEquivalenceError::OutputDigest {
            expected: expected.output_digest.clone(),
            actual: actual.output_digest.clone(),
        });
    }
    if expected.receipt != actual.receipt {
        return Err(ReplayEquivalenceError::Receipt);
    }
    if expected.diagnostics != actual.diagnostics {
        return Err(ReplayEquivalenceError::Diagnostics);
    }
    Ok(())
}

fn canonical_diagnostics(diagnostics: &[DecisionDiagnostic]) -> Vec<CanonicalDiagnostic> {
    diagnostics
        .iter()
        .map(|diagnostic| CanonicalDiagnostic {
            code: diagnostic.code.clone(),
            field: diagnostic.field.clone(),
            message: diagnostic.message.clone(),
        })
        .collect()
}

fn run_fixture(fixture: &ReplayFixture) -> Result<ExecutionResult, ExecutorError> {
    let request = fixture
        .request()
        .map_err(|error| ExecutorError::Configuration(error.to_string()))?;
    execute_pipeline_with_deterministic_request(
        &mut passthrough_pipeline(),
        Some(fixture.input.clone()),
        request,
    )
}

fn fixed_fixture() -> ReplayFixture {
    ReplayFixture {
        timestamp: fixed_timestamp(),
        facts: ExecutionFacts::default(),
        options: ExecutionOptions::default(),
        input: replay_input(FIRST_INPUT_VALUE, SECOND_INPUT_VALUE),
    }
}

fn fixed_timestamp() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(
        TEST_TIMESTAMP_YEAR,
        TEST_TIMESTAMP_MONTH,
        TEST_TIMESTAMP_DAY,
        TEST_TIMESTAMP_HOUR,
        TEST_TIMESTAMP_MINUTE,
        TEST_TIMESTAMP_SECOND,
    )
    .single()
    .expect("fixed replay timestamp should be valid")
}

fn replay_input(first: i64, second: i64) -> DataFrame {
    df!("value" => [first, second]).expect("replay input should build")
}

fn passthrough_pipeline() -> Pipeline {
    let mut pipeline = Pipeline::new();
    pipeline.pipeline = vec![Node::new(
        "passthrough".try_into().expect("valid fixture ID"),
        "Passthrough",
    )];
    pipeline
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_helper_accepts_equivalent_fixed_fact_runs() {
        let fixture = fixed_fixture();
        let first = run_fixture(&fixture).expect("first fixed replay should execute");
        let second = run_fixture(&fixture).expect("second fixed replay should execute");
        let first_evidence = canonical_replay_evidence(&first);
        let second_evidence = canonical_replay_evidence(&second);

        assert_replay_equivalent(&first_evidence, &second_evidence)
            .expect("same fixed proof request should replay equivalently");
        assert!(first_evidence.receipt.options.proof_mode);
    }

    #[test]
    fn replay_helper_rejects_changed_input_digest() {
        let fixture = fixed_fixture();
        let mut changed = fixture.clone();
        changed.input = replay_input(FIRST_INPUT_VALUE, CHANGED_INPUT_VALUE);
        let expected = run_fixture(&fixture).expect("expected fixed replay should execute");
        let actual = run_fixture(&changed).expect("changed replay should execute");
        let expected_evidence = canonical_replay_evidence(&expected);
        let actual_evidence = canonical_replay_evidence(&actual);

        let error = assert_replay_equivalent(&expected_evidence, &actual_evidence)
            .expect_err("changed input should not claim replay equivalence");

        assert!(matches!(error, ReplayEquivalenceError::OutputDigest { .. }));
    }

    #[test]
    fn replay_helper_missing_facts_fail_closed_before_execution() {
        let mut options = ExecutionOptions::default();
        options.execution_timestamp = Some(fixed_timestamp());
        let error = DeterministicExecutionRequest::from_options(options)
            .expect_err("proof replay without execution facts should fail closed");

        assert_eq!(
            error,
            DeterministicExecutionRequestError::MissingExecutionFacts
        );
    }
}
