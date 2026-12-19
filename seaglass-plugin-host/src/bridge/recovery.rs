//! Crash auto-respawn and fail-closed circuit breaker for persistent NDJSON process-port sessions.

/// Bounded crash-recovery and circuit-breaker policy for `persistent_ndjson` sessions.
///
/// Defaults are fail-closed (`max_restarts = 0`, `circuit_breaker_threshold = 1`), matching
/// strict single-session teardown unless crash recovery is explicitly enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessPortResiliencePolicy {
    pub max_restarts: u32,
    pub circuit_breaker_threshold: u32,
}

impl ProcessPortResiliencePolicy {
    /// Fail-closed default: zero automatic restarts and immediate circuit opening on failure.
    pub const fn fail_closed() -> Self {
        Self {
            max_restarts: 0,
            circuit_breaker_threshold: 1,
        }
    }

    /// Override the maximum number of automatic crash-respawn attempts.
    pub const fn with_max_restarts(mut self, max_restarts: u32) -> Self {
        self.max_restarts = max_restarts;
        self
    }

    /// Override the consecutive failure threshold that trips the circuit breaker fail-closed.
    pub const fn with_circuit_breaker_threshold(mut self, threshold: u32) -> Self {
        self.circuit_breaker_threshold = threshold;
        self
    }
}

impl Default for ProcessPortResiliencePolicy {
    fn default() -> Self {
        Self::fail_closed()
    }
}

/// Snapshot of runtime restart and circuit-breaker counters for a `ProcessPortHost`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProcessPortResilienceMetrics {
    pub total_restarts: u32,
    pub consecutive_failures: u32,
    pub circuit_open: bool,
}

#[derive(Debug)]
pub(crate) struct ResilientSessionState {
    pub(crate) session: Option<super::channel::PersistentProcessPort>,
    pub(crate) total_restarts: u32,
    pub(crate) consecutive_failures: u32,
    pub(crate) circuit_open: bool,
}

impl ResilientSessionState {
    pub(crate) const fn new(session: Option<super::channel::PersistentProcessPort>) -> Self {
        Self {
            session,
            total_restarts: 0,
            consecutive_failures: 0,
            circuit_open: false,
        }
    }

    pub(crate) const fn metrics(&self) -> ProcessPortResilienceMetrics {
        ProcessPortResilienceMetrics {
            total_restarts: self.total_restarts,
            consecutive_failures: self.consecutive_failures,
            circuit_open: self.circuit_open,
        }
    }
}

/// Execute a persistent NDJSON request with bounded crash-respawn and fail-closed circuit breaker.
pub(crate) fn call_persistent_with_resilience(
    host: &super::single::ProcessPortHost,
    state: &mut ResilientSessionState,
    request: &seaglass_registry_model::ProcessPortRequest,
) -> Result<seaglass_registry_model::ProcessPortResponse, String> {
    debug_assert!(!host.timeout.is_zero());
    debug_assert!(host.max_response_bytes > 0);
    if host.resilience.max_restarts == 0 && state.session.is_none() {
        return Err("persistent process-port session is no longer active".to_string());
    }
    if state.circuit_open {
        return Err("process-port circuit breaker is open after repeated failures".to_string());
    }

    if state.session.is_none() {
        respawn_and_rehandshake(host, state)?;
    }

    let first_attempt = invoke_live_session(state, request, host.timeout);
    match first_attempt {
        Ok(response) => {
            state.consecutive_failures = 0;
            debug_assert!(!state.circuit_open);
            Ok(response)
        }
        Err(first_err) => recover_after_failure(host, state, request, first_err),
    }
}

fn invoke_live_session(
    state: &mut ResilientSessionState,
    request: &seaglass_registry_model::ProcessPortRequest,
    timeout: std::time::Duration,
) -> Result<seaglass_registry_model::ProcessPortResponse, String> {
    debug_assert!(!timeout.is_zero());
    let session = state
        .session
        .as_mut()
        .ok_or_else(|| "persistent process-port session is no longer active".to_string())?;
    let result = session.call(request, timeout);
    if result.is_err() && session.is_poisoned() {
        state.session = None;
    }
    debug_assert!(result.is_ok() || state.session.is_none() || !timeout.is_zero());
    result
}

fn recover_after_failure(
    host: &super::single::ProcessPortHost,
    state: &mut ResilientSessionState,
    request: &seaglass_registry_model::ProcessPortRequest,
    initial_err: String,
) -> Result<seaglass_registry_model::ProcessPortResponse, String> {
    debug_assert!(!initial_err.is_empty());
    let policy = host.resilience;
    state.consecutive_failures = state.consecutive_failures.saturating_add(1);
    if should_trip_circuit(policy, state.consecutive_failures) {
        state.circuit_open = true;
        return Err(format_circuit_error(
            policy,
            state.consecutive_failures,
            &initial_err,
        ));
    }
    if policy.max_restarts == 0 || !is_recoverable_crash_error(&initial_err) {
        return Err(initial_err);
    }

    let mut last_err = initial_err;
    while state.total_restarts < policy.max_restarts && !state.circuit_open {
        respawn_and_rehandshake(host, state)?;
        match invoke_live_session(state, request, host.timeout) {
            Ok(response) => {
                state.consecutive_failures = 0;
                debug_assert!(!state.circuit_open);
                return Ok(response);
            }
            Err(retry_err) => {
                state.consecutive_failures = state.consecutive_failures.saturating_add(1);
                if should_trip_circuit(policy, state.consecutive_failures) {
                    state.circuit_open = true;
                    return Err(format_circuit_error(
                        policy,
                        state.consecutive_failures,
                        &retry_err,
                    ));
                }
                if !is_recoverable_crash_error(&retry_err) {
                    return Err(retry_err);
                }
                last_err = retry_err;
            }
        }
    }
    debug_assert!(state.circuit_open || state.total_restarts >= policy.max_restarts);
    Err(last_err)
}

/// Atomically respawn a persistent worker and re-verify `executable_blake3` + `Manifest`.
pub(crate) fn respawn_and_rehandshake(
    host: &super::single::ProcessPortHost,
    state: &mut ResilientSessionState,
) -> Result<(), String> {
    debug_assert_eq!(
        host.session_mode,
        seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson
    );
    if state.circuit_open {
        return Err("process-port circuit breaker is open after repeated failures".to_string());
    }
    if state.total_restarts >= host.resilience.max_restarts {
        state.circuit_open = true;
        return Err(format!(
            "process-port restart budget exhausted ({} restarts)",
            host.resilience.max_restarts
        ));
    }

    let target = super::handshake::ExchangeTarget {
        executable: &host.executable,
        args: &host.args,
        timeout: host.timeout,
        max_response_bytes_u64: host.max_response_bytes_u64,
        max_response_bytes: host.max_response_bytes,
        session_mode: host.session_mode,
        sandbox: host.sandbox,
        handoff_dir: host.handoff_dir.as_deref(),
        executable_blake3: host.executable_blake3.as_deref(),
    };
    let (manifest, new_session) = match super::handshake::perform_manifest_exchange(&target) {
        Ok(pair) => pair,
        Err(error) => {
            let message = error.to_string();
            record_respawn_failure(host.resilience, state, &message);
            return Err(message);
        }
    };
    if let Err(error) = super::handshake::validate_manifest(&manifest, host.policy.limits) {
        let message = error.to_string();
        record_respawn_failure(host.resilience, state, &message);
        return Err(message);
    }
    if manifest.provider.name != host.manifest.provider.name {
        let message = "respawned process-port manifest provider name mismatch".to_string();
        state.circuit_open = true;
        return Err(message);
    }
    let Some(session) = new_session else {
        state.circuit_open = true;
        return Err("respawned persistent process-port returned no active session".to_string());
    };
    state.session = Some(session);
    state.total_restarts = state.total_restarts.saturating_add(1);
    debug_assert!(state.session.is_some());
    Ok(())
}

fn record_respawn_failure(
    policy: ProcessPortResiliencePolicy,
    state: &mut ResilientSessionState,
    message: &str,
) {
    debug_assert!(!message.is_empty());
    state.consecutive_failures = state.consecutive_failures.saturating_add(1);
    if is_attestation_tamper_error(message)
        || should_trip_circuit(policy, state.consecutive_failures)
    {
        state.circuit_open = true;
    }
}

const fn should_trip_circuit(
    policy: ProcessPortResiliencePolicy,
    consecutive_failures: u32,
) -> bool {
    policy.circuit_breaker_threshold == 0
        || consecutive_failures >= policy.circuit_breaker_threshold
}

fn is_attestation_tamper_error(message: &str) -> bool {
    message.contains("BLAKE3") || message.contains("digest mismatch")
}

fn is_recoverable_crash_error(message: &str) -> bool {
    message.contains("closed stdout unexpectedly (EOF)")
        || message.contains("failed to write request to persistent process-port stdin")
        || message.contains("exited unexpectedly")
        || message.contains("child is no longer running")
        || message.contains("failed to read persistent process-port stdout")
}

fn format_circuit_error(
    policy: ProcessPortResiliencePolicy,
    consecutive_failures: u32,
    cause: &str,
) -> String {
    if policy.max_restarts == 0 {
        cause.to_string()
    } else {
        format!(
            "process-port circuit breaker opened after {consecutive_failures} consecutive failures: {cause}"
        )
    }
}
