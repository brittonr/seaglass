//! Human-readable text and JSON output helpers for P2P ticket commands.

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

/// Argument descriptor pairing a clap ID with its CLI flag spelling.
pub(super) struct NumericFlag {
    pub(super) arg_name: &'static str,
    pub(super) cli_flag: &'static str,
}

/// Format a deterministic human-readable ticket inspection summary (never echoing key bytes).
pub fn inspect_summary_text(report: &super::model::InspectReport) -> String {
    debug_assert_ne!(report.schema_version, "");
    let mut out = String::new();
    let status = if report.valid && report.action_allowed {
        "ALLOWED"
    } else {
        "DENIED"
    };
    out.push_str(&format!(
        "Seaglass Share Ticket [{status}] ({})\n",
        report.schema_version
    ));
    if let Some(claims) = &report.claims {
        out.push_str(&format!("  ticket_id    : {}\n", claims.ticket_id));
        out.push_str(&format!("  doc_id       : {}\n", claims.doc_id));
        out.push_str(&format!("  scope        : {}\n", claims.scope.as_str()));
        out.push_str(&format!("  issued_epoch : {}\n", claims.issued_epoch_secs));
        out.push_str(&format!("  expires_epoch: {}\n", claims.expires_epoch_secs));
        out.push_str(&format!(
            "  capabilities : {}\n",
            claims.allowed_capabilities.join(", ")
        ));
    }
    if let Some(action) = report.checked_action {
        out.push_str(&format!("  action       : {}\n", action.as_str()));
    }
    out.push_str(&format!("  expired      : {}\n", report.expired));
    out.push_str(&format!("  revoked      : {}\n", report.revoked));
    if let Some(reason) = &report.denial_reason {
        out.push_str(&format!("  reason       : {reason}\n"));
    }
    debug_assert_ne!(out.len(), 0);
    out
}

pub(super) fn required_arg(sub: &clap::ArgMatches, name: &str) -> Result<String> {
    sub.get_one::<String>(name)
        .cloned()
        .ok_or_else(|| Error::InvalidArguments {
            message: format!("required argument '{name}' was not provided"),
        })
}

pub(super) fn parse_u64_flag(sub: &clap::ArgMatches, flag: NumericFlag) -> Result<u64> {
    let raw = required_arg(sub, flag.arg_name)?;
    raw.trim()
        .parse::<u64>()
        .map_err(|_| Error::InvalidArguments {
            message: format!("{} must be an unsigned integer, got '{raw}'", flag.cli_flag),
        })
}

pub(super) fn parse_optional_u64_flag(
    sub: &clap::ArgMatches,
    flag: NumericFlag,
) -> Result<Option<u64>> {
    match sub.get_one::<String>(flag.arg_name) {
        Some(raw) => raw
            .trim()
            .parse::<u64>()
            .map(Some)
            .map_err(|_| Error::InvalidArguments {
                message: format!("{} must be an unsigned integer, got '{raw}'", flag.cli_flag),
            }),
        None => Ok(None),
    }
}

pub(super) fn print_json<T: serde::Serialize>(value: &T) -> Result<()> {
    let rendered = serde_json::to_string_pretty(value).map_err(|err| Error::ExecutionFailure {
        stage: crate::cli::errors::FailedStage::Execution,
        reason: Error::operator_failure_reason(format!("failed to serialize output: {err}")),
    })?;
    println!("{rendered}");
    Ok(())
}
