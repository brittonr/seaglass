//! Debounce service for handling delayed actions
//!
//! This service provides platform-agnostic debounce functionality for components.
//! It abstracts the platform timer implementation (gloo_timers on WASM).
//!
//! All platform I/O (timers) is contained here instead of being used directly
//! in components, following the functional core/imperative shell pattern.

/// Platform-agnostic async delay for use in debounce patterns.
///
/// This function abstracts the platform timer implementation:
/// - Uses gloo_timers on WASM (web target)
/// - Could use other timers on native if needed in the future
///
/// # Arguments
/// * `ms` - Delay duration in milliseconds
///
/// # Usage
/// ```rust,no_run,ignore
/// use crate::services::debounce_service::debounce_delay;
///
/// // In component event handler:
/// spawn(async move {
///     debounce_delay(150).await;
///     // Action after delay
/// });
/// ```
pub async fn debounce_delay(ms: u32) {
    gloo_timers::future::TimeoutFuture::new(ms).await;
}

/// Common debounce delays used throughout the application
pub mod delays {
    /// Delay for hiding dropdown/popover after blur (allows click selection)
    pub const BLUR_HIDE_DELAY: u32 = 150;

    /// Delay for hiding autocomplete suggestions after blur
    pub const AUTOCOMPLETE_HIDE_DELAY: u32 = 200;
}
