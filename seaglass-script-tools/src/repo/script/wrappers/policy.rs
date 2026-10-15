//! Pure policy decisions for Rust-backed repository script wrappers.
//!
//! Functional core: maps explicit wrapper completion/failure facts to process
//! exit decisions. Wrapper binaries remain responsible for argument parsing,
//! command execution, stderr, and `std::process::exit`.

pub const SUCCESS_EXIT_CODE: i32 = 0;
pub const GENERAL_FAILURE_EXIT_CODE: i32 = 1;
pub const USAGE_EXIT_CODE: i32 = 64;

const FIRST_FAILURE_EXIT_CODE: i32 = 1;
const USAGE_PREFIX: &str = "usage:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitFailure<'a> {
    CommandFailed { status: i32 },
    Message { message: &'a str },
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitRequest<'a> {
    pub failure: Option<ExitFailure<'a>>,
}

impl<'a> ExitRequest<'a> {
    pub fn success() -> Self {
        Self { failure: None }
    }

    pub fn failure(failure: ExitFailure<'a>) -> Self {
        Self {
            failure: Some(failure),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitReason {
    Success,
    CommandStatus,
    Usage,
    GeneralFailure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitDecision {
    pub exit_code: i32,
    pub reason: ExitReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PolicyError {
    #[error("command status must be a positive failure exit code, got {status}")]
    InvalidCommandStatus { status: i32 },
}

pub fn classify_exit(request: ExitRequest<'_>) -> Result<ExitDecision, PolicyError> {
    let Some(failure) = request.failure else {
        return Ok(ExitDecision {
            exit_code: SUCCESS_EXIT_CODE,
            reason: ExitReason::Success,
        });
    };

    match failure {
        ExitFailure::CommandFailed { status } => command_status_decision(status),
        ExitFailure::Message { message } if message.starts_with(USAGE_PREFIX) => Ok(ExitDecision {
            exit_code: USAGE_EXIT_CODE,
            reason: ExitReason::Usage,
        }),
        ExitFailure::Message { .. } | ExitFailure::Other => Ok(ExitDecision {
            exit_code: GENERAL_FAILURE_EXIT_CODE,
            reason: ExitReason::GeneralFailure,
        }),
    }
}

fn command_status_decision(status: i32) -> Result<ExitDecision, PolicyError> {
    if status < FIRST_FAILURE_EXIT_CODE {
        return Err(PolicyError::InvalidCommandStatus { status });
    }
    Ok(ExitDecision {
        exit_code: status,
        reason: ExitReason::CommandStatus,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMAND_FAILURE_STATUS: i32 = 17;
    const USAGE_MESSAGE: &str = "usage: wrapper --flag";
    const GENERAL_MESSAGE: &str = "missing tool";
    const INVALID_SUCCESS_STATUS: i32 = 0;
    const INVALID_NEGATIVE_STATUS: i32 = -1;

    #[test]
    fn success_request_exits_zero() {
        let decision = classify_exit(ExitRequest::success()).expect("success request is valid");

        assert_eq!(
            decision,
            ExitDecision {
                exit_code: SUCCESS_EXIT_CODE,
                reason: ExitReason::Success,
            }
        );
    }

    #[test]
    fn command_failure_preserves_command_status() {
        let decision = classify_exit(ExitRequest::failure(ExitFailure::CommandFailed {
            status: COMMAND_FAILURE_STATUS,
        }))
        .expect("positive command failure status is valid");

        assert_eq!(
            decision,
            ExitDecision {
                exit_code: COMMAND_FAILURE_STATUS,
                reason: ExitReason::CommandStatus,
            }
        );
    }

    #[test]
    fn usage_message_maps_to_usage_exit_code() {
        let decision = classify_exit(ExitRequest::failure(ExitFailure::Message {
            message: USAGE_MESSAGE,
        }))
        .expect("usage message is valid");

        assert_eq!(decision.exit_code, USAGE_EXIT_CODE);
        assert_eq!(decision.reason, ExitReason::Usage);
    }

    #[test]
    fn general_message_maps_to_general_failure() {
        let decision = classify_exit(ExitRequest::failure(ExitFailure::Message {
            message: GENERAL_MESSAGE,
        }))
        .expect("general message is valid");

        assert_eq!(decision.exit_code, GENERAL_FAILURE_EXIT_CODE);
        assert_eq!(decision.reason, ExitReason::GeneralFailure);
    }

    #[test]
    fn other_failure_maps_to_general_failure() {
        let decision = classify_exit(ExitRequest::failure(ExitFailure::Other))
            .expect("other failure is valid");

        assert_eq!(decision.exit_code, GENERAL_FAILURE_EXIT_CODE);
        assert_eq!(decision.reason, ExitReason::GeneralFailure);
    }

    #[test]
    fn owner_export_preserves_usage_decision() {
        let decision = crate::script_wrapper_policy_owner::classify_exit(
            crate::script_wrapper_policy_owner::ExitRequest::failure(
                crate::script_wrapper_policy_owner::ExitFailure::Message {
                    message: USAGE_MESSAGE,
                },
            ),
        )
        .expect("usage message is valid through owner export");

        assert_eq!(
            decision.exit_code,
            crate::script_wrapper_policy_owner::USAGE_EXIT_CODE
        );
        assert_eq!(
            decision.reason,
            crate::script_wrapper_policy_owner::ExitReason::Usage
        );
    }

    #[test]
    fn zero_command_status_is_rejected() {
        let error = classify_exit(ExitRequest::failure(ExitFailure::CommandFailed {
            status: INVALID_SUCCESS_STATUS,
        }))
        .expect_err("zero is not a failure status");

        assert_eq!(
            error,
            PolicyError::InvalidCommandStatus {
                status: INVALID_SUCCESS_STATUS,
            }
        );
    }

    #[test]
    fn negative_command_status_is_rejected() {
        let error = classify_exit(ExitRequest::failure(ExitFailure::CommandFailed {
            status: INVALID_NEGATIVE_STATUS,
        }))
        .expect_err("negative status is invalid");

        assert_eq!(
            error,
            PolicyError::InvalidCommandStatus {
                status: INVALID_NEGATIVE_STATUS,
            }
        );
    }
}
