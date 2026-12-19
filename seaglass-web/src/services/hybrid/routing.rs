//! Pure hybrid Browser <-> Daemon offload policy, decision engine, and loopback URL validator.

/// Default automatic offload threshold (64 MiB = 67,108,864 bytes).
pub const DEFAULT_OFFLOAD_THRESHOLD_BYTES: u64 = 67_108_864;

const fn default_threshold_bytes() -> u64 {
    DEFAULT_OFFLOAD_THRESHOLD_BYTES
}

/// User-configured execution mode preference for hybrid browser/daemon pipelines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OffloadMode {
    #[default]
    Auto,
    LocalWasm,
    DaemonOffload,
}

impl OffloadMode {
    /// Canonical lowercase label for UI badges and diagnostics.
    pub const fn as_str(self) -> &'static str {
        if matches!(self, Self::Auto) {
            "auto"
        } else if matches!(self, Self::LocalWasm) {
            "local_wasm"
        } else {
            "daemon_offload"
        }
    }
}

/// Pure offload policy governing when payloads route to the local native daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OffloadPolicy {
    #[serde(default = "default_threshold_bytes")]
    pub threshold_bytes: u64,
    #[serde(default)]
    pub force_mode: OffloadMode,
}

impl Default for OffloadPolicy {
    fn default() -> Self {
        Self {
            threshold_bytes: DEFAULT_OFFLOAD_THRESHOLD_BYTES,
            force_mode: OffloadMode::Auto,
        }
    }
}

/// Resolved execution plane chosen by [`decide_execution_target`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionTarget {
    LocalWasm,
    DaemonOffload,
}

impl ExecutionTarget {
    /// Human-readable badge string (`LOCAL WASM` or `DAEMON OFFLOAD`).
    pub const fn badge_label(self) -> &'static str {
        if matches!(self, Self::LocalWasm) {
            "LOCAL WASM"
        } else {
            "DAEMON OFFLOAD"
        }
    }
}

/// Structured decision output explaining why a payload routes locally or to the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OffloadDecision {
    pub target: ExecutionTarget,
    pub payload_bytes: u64,
    pub threshold_bytes: u64,
    pub policy_mode: OffloadMode,
    pub is_daemon_reachable: bool,
    pub requires_daemon_unavailable: bool,
    pub reason: String,
}

/// Pure decision function routing a payload to `LocalWasm` or `DaemonOffload`.
pub fn decide_execution_target(
    payload_bytes: u64,
    policy: &OffloadPolicy,
    is_daemon_reachable: bool,
) -> OffloadDecision {
    let mode_label = policy.force_mode.as_str();
    debug_assert_ne!(mode_label, "");
    let decision = if matches!(policy.force_mode, OffloadMode::LocalWasm) {
        OffloadDecision {
            target: ExecutionTarget::LocalWasm,
            payload_bytes,
            threshold_bytes: policy.threshold_bytes,
            policy_mode: policy.force_mode,
            is_daemon_reachable,
            requires_daemon_unavailable: false,
            reason: "Policy forced LocalWasm execution.".to_string(),
        }
    } else if matches!(policy.force_mode, OffloadMode::DaemonOffload) {
        OffloadDecision {
            target: ExecutionTarget::DaemonOffload,
            payload_bytes,
            threshold_bytes: policy.threshold_bytes,
            policy_mode: policy.force_mode,
            is_daemon_reachable,
            requires_daemon_unavailable: !is_daemon_reachable,
            reason: if is_daemon_reachable {
                "Policy forced DaemonOffload execution.".to_string()
            } else {
                "Policy forced DaemonOffload, but local daemon is currently unreachable."
                    .to_string()
            },
        }
    } else {
        decide_auto_target(payload_bytes, policy, is_daemon_reachable)
    };
    debug_assert_ne!(decision.reason, "");
    decision
}

fn decide_auto_target(
    payload_bytes: u64,
    policy: &OffloadPolicy,
    is_daemon_reachable: bool,
) -> OffloadDecision {
    debug_assert!(matches!(policy.force_mode, OffloadMode::Auto));
    let decision = if payload_bytes >= policy.threshold_bytes && is_daemon_reachable {
        OffloadDecision {
            target: ExecutionTarget::DaemonOffload,
            payload_bytes,
            threshold_bytes: policy.threshold_bytes,
            policy_mode: policy.force_mode,
            is_daemon_reachable,
            requires_daemon_unavailable: false,
            reason: format!(
                "Payload ({payload_bytes} B) meets or exceeds auto threshold ({} B); offloading to local daemon.",
                policy.threshold_bytes
            ),
        }
    } else if payload_bytes >= policy.threshold_bytes {
        OffloadDecision {
            target: ExecutionTarget::LocalWasm,
            payload_bytes,
            threshold_bytes: policy.threshold_bytes,
            policy_mode: policy.force_mode,
            is_daemon_reachable,
            requires_daemon_unavailable: true,
            reason: format!(
                "Payload ({payload_bytes} B) exceeds auto threshold ({} B), but daemon is offline; falling back to LocalWasm.",
                policy.threshold_bytes
            ),
        }
    } else {
        OffloadDecision {
            target: ExecutionTarget::LocalWasm,
            payload_bytes,
            threshold_bytes: policy.threshold_bytes,
            policy_mode: policy.force_mode,
            is_daemon_reachable,
            requires_daemon_unavailable: false,
            reason: format!(
                "Payload ({payload_bytes} B) is below auto threshold ({} B); executing in LocalWasm.",
                policy.threshold_bytes
            ),
        }
    };
    debug_assert_eq!(decision.payload_bytes, payload_bytes);
    decision
}

/// Errors produced when validating a daemon base URL for offload requests.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LoopbackUrlError {
    #[error("invalid daemon URL: {reason}")]
    Invalid { reason: String },
    #[error("non-loopback daemon host '{host}' rejected (fail-closed loopback policy)")]
    NonLoopbackRejected { host: String },
}

/// Validate a daemon base URL, failing closed on non-loopback hosts by default.
pub fn validate_loopback_base_url(
    base_url: &str,
    allow_non_loopback: bool,
) -> Result<String, LoopbackUrlError> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) || trimmed.contains(' ') {
        return Err(LoopbackUrlError::Invalid {
            reason: "URL must be non-empty and free of whitespace or control characters"
                .to_string(),
        });
    }
    if trimmed.contains('?') || trimmed.contains('#') {
        return Err(LoopbackUrlError::Invalid {
            reason: "base URL must not contain query or fragment components".to_string(),
        });
    }
    let rest = if let Some(stripped) = trimmed.strip_prefix("http://") {
        stripped
    } else if let Some(stripped) = trimmed.strip_prefix("https://") {
        stripped
    } else {
        return Err(LoopbackUrlError::Invalid {
            reason: "base URL must start with http:// or https://".to_string(),
        });
    };
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(LoopbackUrlError::Invalid {
            reason: "base URL authority must be non-empty and must not contain userinfo"
                .to_string(),
        });
    }
    let host = extract_and_validate_host(authority)?;
    debug_assert_ne!(host, "");
    if !allow_non_loopback && !is_loopback_host(host) {
        return Err(LoopbackUrlError::NonLoopbackRejected {
            host: host.to_string(),
        });
    }
    debug_assert_ne!(trimmed, "");
    Ok(trimmed.to_string())
}

fn extract_and_validate_host(authority: &str) -> Result<&str, LoopbackUrlError> {
    debug_assert_ne!(authority, "");
    if let Some(bracketed) = authority.strip_prefix('[') {
        let Some((ipv6_host, after_bracket)) = bracketed.split_once(']') else {
            return Err(LoopbackUrlError::Invalid {
                reason: "unclosed IPv6 bracket in host".to_string(),
            });
        };
        if !after_bracket.is_empty() {
            let Some(port_str) = after_bracket.strip_prefix(':') else {
                return Err(LoopbackUrlError::Invalid {
                    reason: "unexpected characters after IPv6 host bracket".to_string(),
                });
            };
            validate_tcp_port(port_str)?;
        }
        debug_assert_ne!(ipv6_host, "");
        return Ok(ipv6_host);
    }
    match authority.split_once(':') {
        Some((host, port_str)) => {
            if host.is_empty() {
                return Err(LoopbackUrlError::Invalid {
                    reason: "missing hostname before port".to_string(),
                });
            }
            validate_tcp_port(port_str)?;
            debug_assert_ne!(host, "");
            Ok(host)
        }
        None => {
            debug_assert_ne!(authority, "");
            Ok(authority)
        }
    }
}

fn validate_tcp_port(port_str: &str) -> Result<(), LoopbackUrlError> {
    if port_str.is_empty() {
        return Err(LoopbackUrlError::Invalid {
            reason: "port must not be empty after ':'".to_string(),
        });
    }
    let parsed_value: u16 = port_str.parse().map_err(|_| LoopbackUrlError::Invalid {
        reason: format!("invalid TCP port '{port_str}'"),
    })?;
    if parsed_value == 0 {
        return Err(LoopbackUrlError::Invalid {
            reason: "TCP port must be between 1 and 65535".to_string(),
        });
    }
    Ok(())
}

const fn is_loopback_host(host: &str) -> bool {
    matches!(host.as_bytes(), b"127.0.0.1" | b"::1") || host.eq_ignore_ascii_case("localhost")
}
