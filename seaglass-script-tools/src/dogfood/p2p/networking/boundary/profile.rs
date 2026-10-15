use super::*;

pub(super) fn validate(p2p: &serde_json::Value) -> Result<()> {
    debug_assert!(p2p.is_object());
    debug_assert!(!HARNESS_GATE.is_empty());

    if p2p.get("status").and_then(serde_json::Value::as_str) != Some("supported") {
        return Err(Error::ProfileStatus);
    }
    if p2p
        .get("required_by_default")
        .and_then(serde_json::Value::as_bool)
        != Some(false)
    {
        return Err(Error::ProfileRequiredByDefault);
    }
    if p2p.get("gate").and_then(serde_json::Value::as_str) != Some(HARNESS_GATE) {
        return Err(Error::ProfileGate);
    }
    if p2p.get("capture_gate").and_then(serde_json::Value::as_str) != Some(CAPTURE_GATE) {
        return Err(Error::ProfileCaptureGate);
    }

    let profile_json = p2p.to_string();
    if !profile_json.contains("public relay/NAT traversal")
        && !profile_json.contains("unlisted P2P modes")
    {
        return Err(Error::ProfileBroadSupportBoundary);
    }

    Ok(())
}
