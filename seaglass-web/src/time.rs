//! Shell-boundary time capture helpers for the web app.
//!
//! These helpers intentionally live in `seaglass-web` so ambient clock reads stay
//! in the imperative shell. Command/viewmodel/document layers should continue to
//! receive explicit timestamps and instants from callers.

use chrono::{DateTime, Local, Utc};

#[cfg(not(target_arch = "wasm32"))]
pub type MergeInstant = std::time::Instant;
#[cfg(target_arch = "wasm32")]
pub type MergeInstant = web_time::Instant;

/// Capture a wall-clock timestamp for command/history metadata.
#[inline]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(tigerstyle::ambient_clock, reason = "web shell boundary clock read")
)]
pub fn command_timestamp() -> DateTime<Utc> {
    Utc::now()
}

/// Capture a monotonic instant for gesture-merge bookkeeping.
#[inline]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "web shell boundary monotonic clock read"
    )
)]
pub fn merge_instant() -> MergeInstant {
    MergeInstant::now()
}

/// Capture an RFC3339 timestamp for persisted/exported metadata.
#[inline]
pub fn rfc3339_timestamp() -> String {
    command_timestamp().to_rfc3339()
}

/// Capture a filename-safe timestamp for downloads/exports.
#[inline]
pub fn filename_timestamp() -> String {
    command_timestamp().format("%Y%m%d_%H%M%S").to_string()
}

/// Capture a filename-safe timestamp in local time for user-visible exports.
#[inline]
pub fn local_filename_timestamp() -> String {
    local_timestamp().format("%Y%m%d_%H%M%S").to_string()
}

/// Capture a local wall-clock timestamp for user-visible reporting.
#[inline]
pub fn local_timestamp() -> DateTime<Local> {
    command_timestamp().with_timezone(&Local)
}

/// Capture a unix timestamp in milliseconds for UI persistence metadata.
#[inline]
pub fn unix_timestamp_millis() -> u64 {
    match u64::try_from(command_timestamp().timestamp_millis()) {
        Ok(timestamp_millis) => timestamp_millis,
        Err(_) => {
            tracing::error!("Unix timestamp millis was negative");
            0
        }
    }
}
