use crate::driver::BrowserDriver;










use std::future::Future;




/// How the wrapper isolates browser state before running the test body.
///
/// Read-only smoke tests use `SharedSession` directly (not this wrapper)
/// because they share a single tab across all tests in the binary.
/// The wrapper always creates a fresh tab, so `SharedSession` semantics
/// are handled separately.
#[derive(Debug, Clone)]
pub enum TestIsolationMode {
    /// Open a fresh tab. No storage cleanup — for tests that don't
    /// touch storage or need consistent state.
    FreshTab,
    /// Open a fresh tab and clear localStorage + sessionStorage before
    /// waiting for app readiness.
    FreshStorage,
    /// Clear storage, seed specific entries, and reload before the test.
    SeededStorage { entries: Vec<(String, String)> },
    /// Reuse the current tab and reset app radios through the debug test hook
    /// after readiness. Only use for tests that do not depend on storage,
    /// file picker state, visual baselines, or browser-global side effects.
    ResetAppState,
}

/// Test context passed to the test body closure.
///
/// Wraps `WebTestHarness<D>` and adds step recording for failure diagnostics.
/// Uses interior mutability for steps so the body can call `step()` while
/// also borrowing `harness` through a shared reference.
pub struct BrowserTestContext<D: BrowserDriver> {
    /// The underlying test harness — exposed for all harness operations.
    pub harness: crate::harness::WebTestHarness<D>,
    steps: std::cell::RefCell<Vec<crate::artifact_owner::StepRecord>>,
    start: seaglass_test_time::MergeInstant,
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
fn duration_millis_u64(duration: std::time::Duration) -> u64 {
    match u64::try_from(duration.as_millis()) {
        Ok(milliseconds) => milliseconds,
        Err(_) => u64::MAX,
    }
}

const fn timing_outcome_for_result<T>(result: &Result<T, crate::harness::HarnessError>) -> crate::timing::TimingOutcome {
    match result {
        Ok(_) => crate::timing::TimingOutcome::Success,
        Err(
            crate::harness::HarnessError::Timeout(_)
            | crate::harness::HarnessError::AppIdleTimeout { .. }
            | crate::harness::HarnessError::AppStateTimeout { .. },
        ) => crate::timing::TimingOutcome::Timeout,
        Err(_) => crate::timing::TimingOutcome::Error,
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
fn record_lifecycle_timing(
    test_name: &str,
    operation: &str,
    started: seaglass_test_time::MergeInstant,
    outcome: crate::timing::TimingOutcome,
) {
    let record = crate::timing::TimingRecord::from_facts(crate::timing::TimingRecordFacts {
        test_name: test_name.to_owned(),
        span_kind: crate::timing::TimingSpanKind::Lifecycle,
        operation: operation.to_owned(),
        target: None,
        outcome,
        elapsed_ms: started.elapsed().as_millis(),
    });
    if let Err(error) = crate::timing::append_timing_record(&crate::timing::default_timing_jsonl_path(), &record) {
        tracing::warn!(error = %error, operation, "failed to append lifecycle timing");
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
fn record_lifecycle_result<T>(
    test_name: &str,
    operation: &str,
    started: seaglass_test_time::MergeInstant,
    result: &Result<T, crate::harness::HarnessError>,
) {
    record_lifecycle_timing(
        test_name,
        operation,
        started,
        timing_outcome_for_result(result),
    );
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
fn retry_attempt_timing_record(
    test_name: &str,
    attempt: u32,
    max_attempts: u32,
    outcome: crate::timing::TimingOutcome,
    elapsed_ms: u128,
) -> crate::timing::TimingRecord {
    crate::timing::TimingRecord::from_facts(crate::timing::TimingRecordFacts {
        test_name: test_name.to_owned(),
        span_kind: crate::timing::TimingSpanKind::Lifecycle,
        operation: RETRY_ATTEMPT_TIMING_OPERATION.to_owned(),
        target: Some(format!("attempt={attempt}/{max_attempts}")),
        outcome,
        elapsed_ms,
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
fn record_retry_attempt_timing(
    test_name: &str,
    attempt: u32,
    max_attempts: u32,
    started: seaglass_test_time::MergeInstant,
    outcome: crate::timing::TimingOutcome,
) {
    let record = retry_attempt_timing_record(
        test_name,
        attempt,
        max_attempts,
        outcome,
        started.elapsed().as_millis(),
    );
    if let Err(error) = crate::timing::append_timing_record(&crate::timing::default_timing_jsonl_path(), &record) {
        tracing::warn!(error = %error, attempt, max_attempts, "failed to append retry attempt timing");
    }
}

impl<D: BrowserDriver> BrowserTestContext<D> {
    /// Record a named checkpoint. Included in the failure bundle if the test fails.
    pub fn step(&self, label: &str) {
        let elapsed_ms = duration_millis_u64(self.start.elapsed());
        tracing::debug!(step = label, elapsed_ms, "test step");
        self.steps.borrow_mut().push(crate::artifact_owner::StepRecord {
            label: label.to_owned(),
            elapsed_ms,
        });
    }

    /// Snapshot of recorded steps (for artifact capture).
    fn steps_snapshot(&self) -> Vec<crate::artifact_owner::StepRecord> {
        self.steps.borrow().clone()
    }
}

/// Default directory for failure artifact bundles (relative to workspace root).
const ARTIFACT_DIR: &str = "target/test-artifacts";

/// Failure phase label for setup/isolation/readiness failures.
const FAILURE_PHASE_PRE_BODY_SETUP: &str = "pre-body setup";

/// Failure phase label for test-body failures.
const FAILURE_PHASE_TEST_BODY: &str = "test body";

/// Lifecycle operation used to represent wrapper retry attempts in timing JSONL.
const RETRY_ATTEMPT_TIMING_OPERATION: &str = "retry_attempt";

/// Hostname shared by normal app tests.
const LOCALHOST_HOST: &str = "localhost";

/// Loopback alias used to isolate SeededStorage from parallel localhost tabs.
const SEEDED_STORAGE_HOST: &str = "127.0.0.1";

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
/// Run an interaction or visual E2E test with managed lifecycle.
///
/// Convenience entry point that creates an `OmpDriver` harness and delegates
/// to [`run_test_with_harness`]. For unit-testing the wrapper itself with
/// `MockDriver`, call `run_test_with_harness` directly.
pub async fn run_browser_test<F>(
    test_name: &str,
    isolation: TestIsolationMode,
    body: F,
) -> Result<(), crate::harness::HarnessError>
where
    F: for<'a> Fn(
        &'a BrowserTestContext<crate::drivers::omp::OmpDriver>,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), crate::harness::HarnessError>> + 'a>>,
{
    let config = crate::config::load_test_config_auto()
        .map_err(|e| crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(e.to_string())))?;
    let total_attempts = config.retry_count.min(crate::harness::MAX_RETRY_COUNT).saturating_add(1);
    let mut retry_attempts = Vec::with_capacity(crate::harness::MAX_RETRY_ATTEMPT_COUNT);

    for attempt in 1..=total_attempts {
        let attempt_started = seaglass_test_time::merge_instant();
        let result = run_browser_test_attempt(
            test_name,
            isolation.clone(),
            &config,
            &body,
            Some(AttemptMetadata {
                attempt,
                max_attempts: total_attempts,
                started: attempt_started,
            }),
        )
        .await;
        record_retry_attempt_timing(
            test_name,
            attempt,
            total_attempts,
            attempt_started,
            timing_outcome_for_result(&result),
        );
        match result {
            Ok(()) => {
                retry_attempts.push(crate::retry::RetryAttemptFact::success(
                    attempt,
                    attempt_started.elapsed().as_millis(),
                ));
                crate::harness::emit_retry_evidence(test_name, total_attempts, &retry_attempts);
                return Ok(());
            }
            Err(error) if attempt < total_attempts => {
                retry_attempts.push(crate::retry::RetryAttemptFact::failure(
                    attempt,
                    crate::harness::retry_failure_class_for_error(&error),
                    attempt_started.elapsed().as_millis(),
                ));
                tracing::warn!(
                    attempt,
                    max_attempts = total_attempts,
                    error = %error,
                    "browser test failed, retrying"
                );
            }
            Err(error) => {
                retry_attempts.push(crate::retry::RetryAttemptFact::failure(
                    attempt,
                    crate::harness::retry_failure_class_for_error(&error),
                    attempt_started.elapsed().as_millis(),
                ));
                crate::harness::emit_retry_evidence(test_name, total_attempts, &retry_attempts);
                return Err(error);
            }
        }
    }
    unreachable!()
}

#[derive(Clone, Copy)]
struct AttemptMetadata {
    attempt: u32,
    max_attempts: u32,
    started: seaglass_test_time::MergeInstant,
}
