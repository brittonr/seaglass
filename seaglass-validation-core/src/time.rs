//! Pure timestamp-formatting helpers for the validation crate.
//!
//! These helpers intentionally do **not** read the clock. Shell callers own time
//! capture and pass explicit `DateTime<Utc>` values into validation APIs.

/// Format an explicit timestamp for filenames and backup paths.
#[inline]
pub fn filename_timestamp(timestamp: &chrono::DateTime<chrono::Utc>) -> String {
    timestamp.format("%Y%m%d_%H%M%S").to_string()
}

/// Format an explicit timestamp as RFC3339 text for document/storage boundaries.
#[inline]
pub fn rfc3339_timestamp(timestamp: &chrono::DateTime<chrono::Utc>) -> String {
    timestamp.to_rfc3339()
}

/// Extract explicit unix epoch milliseconds for deterministic ID synthesis.
#[inline]
pub fn unix_timestamp_millis(timestamp: &chrono::DateTime<chrono::Utc>) -> i64 {
    timestamp.timestamp_millis()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn filename_timestamp_formats_for_exports() {
        let timestamp = chrono::Utc
            .with_ymd_and_hms(2026, 4, 12, 0, 35, 42)
            .unwrap();
        assert_eq!(filename_timestamp(&timestamp), "20260412_003542");
    }

    #[test]
    fn rfc3339_timestamp_preserves_offset_and_precision() {
        let timestamp = chrono::Utc
            .with_ymd_and_hms(2026, 4, 12, 0, 35, 42)
            .unwrap();
        assert_eq!(rfc3339_timestamp(&timestamp), "2026-04-12T00:35:42+00:00");
    }

    #[test]
    fn unix_timestamp_millis_matches_chrono_epoch_math() {
        let timestamp = chrono::Utc
            .with_ymd_and_hms(2026, 4, 12, 0, 35, 42)
            .unwrap();
        assert_eq!(unix_timestamp_millis(&timestamp), 1_775_954_142_000);
    }
}
