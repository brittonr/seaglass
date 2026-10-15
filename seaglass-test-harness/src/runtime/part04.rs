const fn timing_outcome_for_result<T>(result: &Result<T, HarnessError>) -> crate::timing::TimingOutcome {
    match result {
        Ok(_) => crate::timing::TimingOutcome::Success,
        Err(
            HarnessError::Timeout(_)
            | HarnessError::AppIdleTimeout { .. }
            | HarnessError::AppStateTimeout { .. }
            | HarnessError::AppReadinessTimeout { .. },
        ) => crate::timing::TimingOutcome::Timeout,
        Err(_) => crate::timing::TimingOutcome::Error,
    }
}

pub(crate) fn retry_failure_class_for_error(error: &HarnessError) -> crate::retry::RetryFailureClass {
    match error {
        HarnessError::Timeout(_)
        | HarnessError::AppIdleTimeout { .. }
        | HarnessError::AppStateTimeout { .. }
        | HarnessError::AppReadinessTimeout { .. } => crate::retry::RetryFailureClass::Timeout,
        HarnessError::PanicDetected(_) => crate::retry::RetryFailureClass::Panic,
        HarnessError::Driver(crate::driver::DriverError::Other(message)) if message.contains("test panicked") => {
            crate::retry::RetryFailureClass::Panic
        }
        _ => crate::retry::RetryFailureClass::Error,
    }
}

pub(crate) fn emit_retry_evidence(
    test_name: &str,
    max_attempts: u32,
    attempts: &[crate::retry::RetryAttemptFact],
) {
    let records = match crate::retry::build_retry_records(test_name, max_attempts, attempts) {
        Ok(records) => records,
        Err(error) => {
            tracing::warn!(error = %error, test_name, "failed to build retry evidence records");
            return;
        }
    };
    let path = crate::retry::retry_jsonl_path_from_env_or_default();
    if let Err(error) = crate::retry::append_retry_records(&path, &records) {
        tracing::warn!(error = %error, path = %path.display(), "failed to append retry evidence records");
    }
}

/// Modifier keys for keyboard shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierKey {
    Ctrl,
    Alt,
    Shift,
    Meta,
}

/// High-level test harness wrapping a `BrowserDriver`.
///
/// Generic over the driver — swap `OmpDriver` for a mock without
/// changing any harness or test code.
pub struct WebTestHarness<D: crate::driver::BrowserDriver> {
    driver: D,
    tab: crate::driver::TabId,
    config: crate::config::TestConfig,
    teardown_called: bool,
    boot_duration: std::sync::OnceLock<std::time::Duration>,
    timing_test_name: Option<String>,
    timing_jsonl_path: std::path::PathBuf,
    timing_records: std::cell::RefCell<Vec<crate::timing::TimingRecord>>,
}
