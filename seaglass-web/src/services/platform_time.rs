//! Platform time abstraction for consistent timing across WASM and native.
//!
//! Imperative shell: Platform-specific time operations.

// Platform-specific instant types
#[cfg(not(target_arch = "wasm32"))]
pub type Instant = std::time::Instant;
#[cfg(target_arch = "wasm32")]
pub type Instant = web_time::Instant;
