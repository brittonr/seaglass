pub(super) fn receipt(receipt: &super::Receipt) -> super::Result<()> {
    debug_assert!(receipt.profile.is_char_boundary(receipt.profile.len()));
    debug_assert!(receipt.command.is_char_boundary(receipt.command.len()));

    non_empty(TextField {
        field: super::PROFILE_PREFIX,
        value: &receipt.profile,
    })?;
    non_empty(TextField {
        field: super::COMMAND_PREFIX,
        value: &receipt.command,
    })?;
    non_empty(TextField {
        field: super::REVISION_PREFIX,
        value: &receipt.revision,
    })?;
    non_empty(TextField {
        field: super::CHECKER_PREFIX,
        value: &receipt.checker,
    })?;
    non_empty(TextField {
        field: super::STATUS_PREFIX,
        value: &receipt.status,
    })?;
    artifacts_present(&receipt.source_artifacts)?;
    non_promoting(receipt)?;
    checker_authority(receipt)?;
    status(receipt)?;
    source_artifacts(receipt)?;
    public_production_boundary(receipt)
}

struct TextField<'a> {
    field: &'static str,
    value: &'a str,
}

fn non_empty(input: TextField<'_>) -> super::Result<()> {
    if input.value.trim().is_empty() {
        Err(super::Error::MissingField { field: input.field })
    } else {
        Ok(())
    }
}

fn artifacts_present(source_artifacts: &[String]) -> super::Result<()> {
    if source_artifacts.is_empty() {
        Err(super::Error::MissingField {
            field: super::SOURCE_ARTIFACTS_PREFIX,
        })
    } else {
        Ok(())
    }
}

fn non_promoting(receipt: &super::Receipt) -> super::Result<()> {
    if receipt.non_promoting {
        Ok(())
    } else {
        Err(super::Error::InvalidField {
            field: super::NON_PROMOTING_PREFIX,
            message: "Steel comparison receipts must be non-promoting".to_string(),
        })
    }
}

fn checker_authority(receipt: &super::Receipt) -> super::Result<()> {
    if receipt.checker == super::STEEL_COMPARISON_CHECKER {
        Err(super::Error::InvalidField {
            field: super::CHECKER_PREFIX,
            message:
                "checker must name the Rust/Nickel source-of-truth checker, not Steel comparison"
                    .to_string(),
        })
    } else {
        Ok(())
    }
}

fn status(receipt: &super::Receipt) -> super::Result<()> {
    debug_assert!(!receipt.status.is_empty());
    debug_assert!(!super::ADVISORY_PASS_STATUS.is_empty());

    if !matches!(
        receipt.status.as_str(),
        super::ADVISORY_PASS_STATUS | super::ADVISORY_FAIL_STATUS | super::BLOCKED_STATUS
    ) {
        return Err(super::Error::InvalidField {
            field: super::STATUS_PREFIX,
            message: format!(
                "expected {}, {}, or {}",
                super::ADVISORY_PASS_STATUS,
                super::ADVISORY_FAIL_STATUS,
                super::BLOCKED_STATUS
            ),
        });
    }
    if receipt.exit_status != super::COMMAND_SUCCESS_EXIT_STATUS
        && receipt.status == super::ADVISORY_PASS_STATUS
    {
        return Err(super::Error::InvalidField {
            field: super::STATUS_PREFIX,
            message: "failed checker output cannot be promoted to advisory pass".to_string(),
        });
    }
    Ok(())
}

fn source_artifacts(receipt: &super::Receipt) -> super::Result<()> {
    for artifact in &receipt.source_artifacts {
        if artifact.starts_with(super::STALE_ARTIFACT_PREFIX)
            || artifact.starts_with(super::MISSING_ARTIFACT_PREFIX)
        {
            return Err(super::Error::InvalidField {
                field: super::SOURCE_ARTIFACTS_PREFIX,
                message: format!("source artifact must be current and present: {artifact}"),
            });
        }
    }
    Ok(())
}

fn public_production_boundary(receipt: &super::Receipt) -> super::Result<()> {
    debug_assert!(!super::PUBLIC_PRODUCTION_PROFILE.is_empty());
    debug_assert!(!super::PUBLIC_PRODUCTION_CLAIM_PREFIX.is_empty());

    if receipt.public_production_claim {
        return Err(super::Error::InvalidField {
            field: super::PUBLIC_PRODUCTION_CLAIM_PREFIX,
            message: "Steel comparison may not emit a production-readiness claim".to_string(),
        });
    }
    if receipt.profile != super::PUBLIC_PRODUCTION_PROFILE {
        return Ok(());
    }
    if receipt.exit_status == super::COMMAND_SUCCESS_EXIT_STATUS {
        return Err(super::Error::InvalidField {
            field: super::EXIT_STATUS_PREFIX,
            message: "public-production profile must remain unsupported/fail-closed".to_string(),
        });
    }
    if matches!(
        receipt.status.as_str(),
        super::ADVISORY_FAIL_STATUS | super::BLOCKED_STATUS
    ) {
        Ok(())
    } else {
        Err(super::Error::InvalidField {
            field: super::STATUS_PREFIX,
            message: "public-production profile must remain blocked or advisory-fail".to_string(),
        })
    }
}
