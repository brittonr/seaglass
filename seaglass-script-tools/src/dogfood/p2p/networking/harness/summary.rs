use super::*;

pub(super) fn validate(summary: &serde_json::Value) -> Result<()> {
    debug_assert!(summary.is_object());
    debug_assert!(!TARGET_BOUNDARY.is_empty());

    validate_fields(summary)?;
    validate_positive(summary)?;
    validate_negative(summary)?;
    validate_artifacts(summary)
}

fn validate_fields(summary: &serde_json::Value) -> Result<()> {
    debug_assert!(summary.is_object());
    debug_assert!(!TARGET_BOUNDARY.is_empty());

    for (field, expected) in expected_fields() {
        let actual = summary
            .get(field)
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        if actual != expected {
            return Err(Error::SummaryFieldMismatch { field, actual });
        }
    }
    Ok(())
}

pub(super) fn expected_fields() -> [(&'static str, serde_json::Value); 9] {
    [
        (
            "profile",
            serde_json::Value::String("p2p-networking".to_owned()),
        ),
        ("status", serde_json::Value::String("pass".to_owned())),
        (
            "target_boundary",
            serde_json::Value::String(TARGET_BOUNDARY.to_owned()),
        ),
        (
            "connection_mode",
            serde_json::Value::String("direct-no-relay-localhost".to_owned()),
        ),
        (
            "transport_path",
            serde_json::Value::String("iroh-quic-agent-rpc-bidi-stream".to_owned()),
        ),
        (
            "relay_mode",
            serde_json::Value::String("disabled".to_owned()),
        ),
        ("public_production", serde_json::Value::Bool(false)),
        ("default_local", serde_json::Value::Bool(false)),
        (
            "unlisted_p2p_modes_supported",
            serde_json::Value::Bool(false),
        ),
    ]
}

fn validate_positive(summary: &serde_json::Value) -> Result<()> {
    debug_assert!(summary.is_object());
    debug_assert!(!TARGET_BOUNDARY.is_empty());

    let positive = summary
        .get("positive")
        .and_then(serde_json::Value::as_object)
        .ok_or(Error::MissingPositive)?;
    if positive.get("status").and_then(serde_json::Value::as_str) != Some("pass")
        || positive.get("outcome").and_then(serde_json::Value::as_str) != Some("ok")
    {
        return Err(Error::PositiveStatus {
            actual: serde_json::Value::Object(positive.clone()),
        });
    }
    validate_positive_identifiers(positive)?;
    validate_positive_direct_address(positive)?;
    if positive
        .get("clean_shutdown")
        .and_then(serde_json::Value::as_bool)
        != Some(true)
    {
        return Err(Error::PositiveCleanShutdown);
    }
    Ok(())
}

fn validate_positive_identifiers(
    positive: &serde_json::Map<String, serde_json::Value>,
) -> Result<()> {
    debug_assert!(!positive.is_empty());
    debug_assert!(!TARGET_BOUNDARY.is_empty());

    for field in ["server_peer_id", "client_peer_id", "reply_request_id"] {
        if positive
            .get(field)
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .is_empty()
        {
            return Err(Error::PositiveMissing { field });
        }
    }
    if positive.get("reply_request_id") != positive.get("request_id") {
        return Err(Error::ReplyRequestIdMismatch);
    }
    Ok(())
}

fn validate_positive_direct_address(
    positive: &serde_json::Map<String, serde_json::Value>,
) -> Result<()> {
    debug_assert!(!positive.is_empty());
    debug_assert!(!TARGET_BOUNDARY.is_empty());

    if positive
        .get("server_direct_addr_count")
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(MISSING_DIRECT_SERVER_ADDRESS_COUNT)
        < MIN_DIRECT_SERVER_ADDRESS_COUNT
    {
        return Err(Error::MissingDirectAddress);
    }
    Ok(())
}

fn validate_negative(summary: &serde_json::Value) -> Result<()> {
    debug_assert!(summary.is_object());
    debug_assert!(!TARGET_BOUNDARY.is_empty());

    let negative = summary
        .get("negative")
        .and_then(serde_json::Value::as_object)
        .ok_or(Error::MissingNegative)?;
    validate_malformed_rejection(negative)?;
    validate_disconnect_cleanup(negative)
}

fn validate_malformed_rejection(
    negative: &serde_json::Map<String, serde_json::Value>,
) -> Result<()> {
    debug_assert!(!negative.is_empty());
    debug_assert!(!TARGET_BOUNDARY.is_empty());

    let malformed = negative
        .get("malformed_unauthorized_rejection")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| Error::MalformedStatus {
            actual: serde_json::Value::Null,
        })?;
    if malformed.get("status").and_then(serde_json::Value::as_str) != Some("pass") {
        return Err(Error::MalformedStatus {
            actual: serde_json::Value::Object(malformed.clone()),
        });
    }
    if malformed
        .get("rejected")
        .and_then(serde_json::Value::as_bool)
        != Some(true)
    {
        return Err(Error::MalformedRejected);
    }
    if malformed
        .get("client_reply_absent_or_closed")
        .and_then(serde_json::Value::as_bool)
        != Some(true)
    {
        return Err(Error::MalformedReply);
    }
    validate_malformed_prerequisite(malformed)
}

fn validate_malformed_prerequisite(
    malformed: &serde_json::Map<String, serde_json::Value>,
) -> Result<()> {
    debug_assert!(!malformed.is_empty());
    debug_assert!(!TARGET_BOUNDARY.is_empty());

    if !malformed
        .get("reported_prerequisite")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .contains("valid agent RPC JSON frame")
    {
        return Err(Error::MalformedPrerequisite);
    }
    Ok(())
}

fn validate_disconnect_cleanup(
    negative: &serde_json::Map<String, serde_json::Value>,
) -> Result<()> {
    debug_assert!(!negative.is_empty());
    debug_assert!(!TARGET_BOUNDARY.is_empty());

    let disconnect = negative
        .get("disconnect_timeout_cleanup")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| Error::DisconnectStatus {
            actual: serde_json::Value::Null,
        })?;
    if disconnect.get("status").and_then(serde_json::Value::as_str) != Some("pass") {
        return Err(Error::DisconnectStatus {
            actual: serde_json::Value::Object(disconnect.clone()),
        });
    }
    if disconnect
        .get("clean_shutdown")
        .and_then(serde_json::Value::as_bool)
        != Some(true)
    {
        return Err(Error::DisconnectCleanShutdown);
    }
    if disconnect
        .get("stale_promotion_evidence")
        .and_then(serde_json::Value::as_bool)
        != Some(false)
    {
        return Err(Error::DisconnectStaleEvidence);
    }
    Ok(())
}

fn validate_artifacts(summary: &serde_json::Value) -> Result<()> {
    debug_assert!(summary.is_object());
    debug_assert!(!SUMMARY_FILE.is_empty());

    let artifacts = summary
        .get("artifacts")
        .and_then(serde_json::Value::as_object);
    if artifacts
        .and_then(|a| a.get("summary"))
        .and_then(serde_json::Value::as_str)
        != Some(SUMMARY_FILE)
        || artifacts
            .and_then(|a| a.get("transcript"))
            .and_then(serde_json::Value::as_str)
            != Some(TRANSCRIPT_FILE)
        || artifacts
            .and_then(|a| a.get("log"))
            .and_then(serde_json::Value::as_str)
            != Some(LOG_FILE)
    {
        return Err(Error::ArtifactRefs);
    }
    Ok(())
}
