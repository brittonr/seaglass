#[derive(Debug, Clone, PartialEq, Eq)]
struct HttpResponseShapeSummary {
    row_count: u64,
    schema_hash: String,
    shaped_bytes: u64,
}

/// Deterministic HTTP webhook response contract failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpWebhookContractError {
    /// The observed status code is not in the host-approved status set.
    StatusNotAccepted { status: u16 },
}

/// Validate an observed HTTP status against explicit host-approved statuses.
pub fn validate_http_webhook_status(
    status: u16,
    accepted_statuses: &[u16],
) -> Result<(), HttpWebhookContractError> {
    if accepted_statuses.contains(&status) {
        Ok(())
    } else {
        Err(HttpWebhookContractError::StatusNotAccepted { status })
    }
}

#[cfg(test)]
mod webhook_tests {
    use super::*;

    const ACCEPTED_STATUS: u16 = 202;
    const REJECTED_STATUS: u16 = 500;

    #[test]
    fn accepts_host_approved_code() {
        let accepted = [ACCEPTED_STATUS];

        validate_http_webhook_status(ACCEPTED_STATUS, &accepted)
            .expect("host-approved status should be accepted");
    }

    #[test]
    fn rejects_unapproved_code() {
        let accepted = [ACCEPTED_STATUS];
        let error = validate_http_webhook_status(REJECTED_STATUS, &accepted)
            .expect_err("unapproved status must fail closed");

        assert_eq!(
            error,
            HttpWebhookContractError::StatusNotAccepted {
                status: REJECTED_STATUS,
            }
        );
    }
}
