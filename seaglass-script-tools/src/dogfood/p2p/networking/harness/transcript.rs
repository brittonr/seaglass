use super::*;

pub(super) fn validate_outputs(transcript: &serde_json::Value, log: &str) -> Result<()> {
    for key in [
        "positive",
        "malformed_unauthorized",
        "disconnect_timeout_cleanup",
    ] {
        if transcript.get(key).is_none() {
            return Err(Error::TranscriptMissing { key });
        }
    }
    for phrase in ["positive:", "malformed:", "disconnect:"] {
        if !log.contains(phrase) {
            return Err(Error::LogMissing { phrase });
        }
    }
    Ok(())
}
