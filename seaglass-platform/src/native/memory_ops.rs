//! Native memory shell for the platform adapter.

use seaglass_platform_core::{PlatformError, StorageInfo};

const BYTES_PER_KIB_U64: u64 = 1024;
const KIB_PER_MIB: u64 = 1024;
const MIB_PER_GIB: u64 = 1024;
const NATIVE_MEMORY_LIMIT_GIB: u64 = 2;
const MEMORY_PRESSURE_PERCENT: u64 = 85;
const PERCENT_DENOMINATOR: u64 = 100;
const CACHE_CLEANUP_THRESHOLD_MIB: u64 = 100;
const LOW_DISK_SPACE_THRESHOLD_GIB: u64 = 1;
const BYTES_PER_KIB_USIZE: usize = 1024;

/// Memory limit for native environments.
pub const NATIVE_MEMORY_LIMIT: u64 = gib_to_bytes(NATIVE_MEMORY_LIMIT_GIB);

const CACHE_CLEANUP_THRESHOLD_BYTES: u64 = mib_to_bytes(CACHE_CLEANUP_THRESHOLD_MIB);
const LOW_DISK_SPACE_THRESHOLD_BYTES: u64 = gib_to_bytes(LOW_DISK_SPACE_THRESHOLD_GIB);

const fn mib_to_bytes(mebibytes: u64) -> u64 {
    mebibytes
        .saturating_mul(KIB_PER_MIB)
        .saturating_mul(BYTES_PER_KIB_U64)
}

const fn gib_to_bytes(gibibytes: u64) -> u64 {
    gibibytes
        .saturating_mul(MIB_PER_GIB)
        .saturating_mul(mib_to_bytes(1))
}

/// Get memory usage for native platforms.
pub(super) fn get_memory_usage() -> Option<usize> {
    #[cfg(target_os = "linux")]
    {
        get_memory_usage_linux()
    }

    #[cfg(target_os = "macos")]
    {
        get_memory_usage_macos()
    }

    #[cfg(target_os = "windows")]
    {
        get_memory_usage_windows()
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

/// Decide whether current usage has crossed the native memory pressure line.
pub(super) fn is_memory_pressure(memory_limit_bytes: u64, usage: Option<usize>) -> bool {
    let Some(usage) = usage else {
        return false;
    };
    let pressure_limit_bytes =
        memory_limit_bytes.saturating_mul(MEMORY_PRESSURE_PERCENT) / PERCENT_DENOMINATOR;
    let Ok(threshold) = usize::try_from(pressure_limit_bytes) else {
        return false;
    };
    usage > threshold
}

/// Build cleanup suggestions from already-collected memory/storage facts.
pub(super) fn suggest_cleanup(
    memory_pressure: bool,
    storage_info: Result<StorageInfo, PlatformError>,
) -> Vec<String> {
    let mut suggestions = memory_suggestions(memory_pressure);
    if let Ok(storage_info) = storage_info {
        append_storage_suggestions(&mut suggestions, &storage_info);
    }
    suggestions
}

fn memory_suggestions(memory_pressure: bool) -> Vec<String> {
    if !memory_pressure {
        return Vec::new();
    }
    [
        "Close other applications to free memory",
        "Restart the application",
        "Process smaller datasets",
        "Enable streaming mode for large files",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime storage advice appends owned strings through non-const collection APIs"
    )
)]
fn append_storage_suggestions(suggestions: &mut Vec<String>, storage_info: &StorageInfo) {
    if storage_info.used_bytes > CACHE_CLEANUP_THRESHOLD_BYTES {
        suggestions.push("Clear application cache".to_string());
    }
    if storage_info
        .available_bytes
        .is_some_and(|available_bytes| available_bytes < LOW_DISK_SPACE_THRESHOLD_BYTES)
    {
        suggestions.push("Free up disk space".to_string());
    }
}

#[cfg(target_os = "linux")]
fn get_memory_usage_linux() -> Option<usize> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if !line.starts_with("VmRSS:") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        let kb = parts.get(1).and_then(|s| s.parse::<usize>().ok())?;
        return Some(kb.saturating_mul(BYTES_PER_KIB_USIZE));
    }
    None
}

#[cfg(target_os = "macos")]
fn get_memory_usage_macos() -> Option<usize> {
    None
}

#[cfg(target_os = "windows")]
fn get_memory_usage_windows() -> Option<usize> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_platform_core::PlatformStorageInfo;

    const TEST_STORAGE_PATH: &str = "/tmp/seaglass-native-memory-test";
    const NO_STORAGE_KEYS: usize = 0;
    const CACHE_CLEANUP: &str = "Clear application cache";
    const LOW_DISK_CLEANUP: &str = "Free up disk space";
    const MEMORY_CLEANUP: &str = "Close other applications to free memory";

    #[test]
    fn cleanup_suggestions_stay_empty_below_native_thresholds() {
        let storage = native_storage_info(
            CACHE_CLEANUP_THRESHOLD_BYTES,
            Some(LOW_DISK_SPACE_THRESHOLD_BYTES),
        );

        let suggestions = suggest_cleanup(false, Ok(storage));

        assert!(suggestions.is_empty());
    }

    #[test]
    fn cleanup_suggestions_include_native_cache_disk_and_memory_pressure() {
        const EXPECTED_SUGGESTION_COUNT: usize = 6;

        let storage = native_storage_info(
            CACHE_CLEANUP_THRESHOLD_BYTES.saturating_add(1),
            Some(LOW_DISK_SPACE_THRESHOLD_BYTES.saturating_sub(1)),
        );

        let suggestions = suggest_cleanup(true, Ok(storage));

        assert_eq!(suggestions.len(), EXPECTED_SUGGESTION_COUNT);
        assert!(suggestions
            .iter()
            .any(|suggestion| suggestion == MEMORY_CLEANUP));
        assert!(suggestions
            .iter()
            .any(|suggestion| suggestion == CACHE_CLEANUP));
        assert!(suggestions
            .iter()
            .any(|suggestion| suggestion == LOW_DISK_CLEANUP));
    }

    #[test]
    fn cleanup_suggestions_ignore_storage_errors_without_panicking() {
        let suggestions =
            suggest_cleanup(false, Err(PlatformError::Storage("blocked".to_string())));

        assert!(suggestions.is_empty());
    }

    fn native_storage_info(used_bytes: u64, available_bytes: Option<u64>) -> StorageInfo {
        let disk_free = available_bytes.unwrap_or_default();
        StorageInfo {
            used_bytes,
            available_bytes,
            total_keys: NO_STORAGE_KEYS,
            platform_specific: PlatformStorageInfo::Native {
                storage_path: TEST_STORAGE_PATH.to_string(),
                disk_free,
            },
        }
    }
}
