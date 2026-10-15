//! WASM memory shell for the platform adapter.

use seaglass_platform_core::{PlatformError, StorageInfo};

const BYTES_PER_KIB_U64: u64 = 1024;
const KIB_PER_MIB: u64 = 1024;
const WASM_MEMORY_LIMIT_MIB: u64 = 512;
const MEMORY_PRESSURE_PERCENT: u64 = 80;
const PERCENT_DENOMINATOR: u64 = 100;
const STORAGE_CLEANUP_THRESHOLD_MIB: u64 = 5;

/// Memory limit for WASM environments.
pub const WASM_MEMORY_LIMIT: u64 = WASM_MEMORY_LIMIT_MIB * KIB_PER_MIB * BYTES_PER_KIB_U64;

const STORAGE_CLEANUP_THRESHOLD_BYTES: u64 =
    STORAGE_CLEANUP_THRESHOLD_MIB * KIB_PER_MIB * BYTES_PER_KIB_U64;

/// Get browser heap usage when the Performance memory extension is available.
pub fn get_memory_usage() -> Option<usize> {
    let performance = get_performance()?;
    get_memory_info(&performance)
}

/// Decide whether current WASM heap usage has crossed the memory pressure line.
pub fn is_memory_pressure(memory_limit: u64, usage: Option<usize>) -> bool {
    let Some(usage) = usage else {
        return false;
    };
    let pressure_limit = memory_limit.saturating_mul(MEMORY_PRESSURE_PERCENT) / PERCENT_DENOMINATOR;
    let Ok(threshold) = usize::try_from(pressure_limit) else {
        return false;
    };
    usage > threshold
}

/// Build cleanup suggestions from already-collected memory/storage facts.
pub fn suggest_cleanup(
    memory_pressure: bool,
    storage_info: Result<StorageInfo, PlatformError>,
) -> Vec<String> {
    let mut suggestions = Vec::new();

    if memory_pressure {
        suggestions.push("Clear browser cache".to_string());
        suggestions.push("Close unused browser tabs".to_string());
        suggestions.push("Reduce dataset size".to_string());
        suggestions.push("Use streaming operations for large datasets".to_string());
    }

    if let Ok(storage_info) = storage_info {
        if storage_info.used_bytes > STORAGE_CLEANUP_THRESHOLD_BYTES {
            suggestions.push("Clear stored application data".to_string());
        }
    }

    suggestions
}

/// Check if the browser Performance API is available.
pub fn is_performance_api_available() -> bool {
    get_performance().is_some()
}

fn get_performance() -> Option<web_sys::Performance> {
    web_sys::window()?.performance()
}

fn get_memory_info(performance: &web_sys::Performance) -> Option<usize> {
    let memory = js_sys::Reflect::get(performance, &"memory".into()).ok()?;

    if memory.is_undefined() {
        return None;
    }

    let used_heap = js_sys::Reflect::get(&memory, &"usedJSHeapSize".into()).ok()?;
    used_heap.as_f64().map(|used| used as usize)
}
