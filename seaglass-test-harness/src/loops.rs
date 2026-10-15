//! Shared polling helpers for the E2E harness.
//!
//! Functional core over async condition checks: keeps timeout cadence logic in one place
//! so harness and shared-session readiness don't drift.

use std::future::Future;

pub(crate) const DEFAULT_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(250);

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"
    )
)]
fn polling_attempts(timeout: std::time::Duration, poll_interval: std::time::Duration) -> u64 {
    if timeout.is_zero() || poll_interval.is_zero() {
        return 1;
    }
    let timeout_nanos = timeout.as_nanos();
    let interval_nanos = poll_interval.as_nanos();
    let rounded_poll_steps = timeout_nanos.div_ceil(interval_nanos);
    match u64::try_from(rounded_poll_steps.saturating_add(1)) {
        Ok(attempts) => attempts,
        Err(_) => u64::MAX,
    }
}

pub(crate) async fn poll_until<F, Fut>(
    timeout: std::time::Duration,
    poll_interval: std::time::Duration,
    mut check: F,
) -> bool
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    let start = seaglass_test_time::merge_instant();
    for _attempt in 0..polling_attempts(timeout, poll_interval) {
        if check().await {
            return true;
        }
        if start.elapsed() > timeout {
            return false;
        }
        tokio::time::sleep(poll_interval).await;
    }
    false
}
