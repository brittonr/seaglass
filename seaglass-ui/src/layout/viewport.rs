//! Viewport dimension handling for different platforms
//!
//! Provides utilities for getting viewport dimensions across platforms.
//! On WASM, reads from the browser window. On native, returns defaults.

use crate::traits::ViewportProvider;
use dioxus::prelude::{ReadableExt, Signal, WritableExt};

#[cfg(target_arch = "wasm32")]
use web_sys::window;

#[cfg(any(test, target_arch = "wasm32"))]
const WEB_PROVIDER_FALLBACK_VIEWPORT_WIDTH_PX: f32 = 800.0;
#[cfg(any(test, target_arch = "wasm32"))]
const WEB_PROVIDER_FALLBACK_VIEWPORT_HEIGHT_PX: f32 = 600.0;
#[cfg(target_arch = "wasm32")]
const WINDOW_FALLBACK_VIEWPORT_WIDTH_PX: f32 = 1920.0;
#[cfg(target_arch = "wasm32")]
const WINDOW_FALLBACK_VIEWPORT_HEIGHT_PX: f32 = 1080.0;
#[cfg(not(target_arch = "wasm32"))]
const NATIVE_DEFAULT_VIEWPORT_WIDTH_PX: f32 = 1280.0;
#[cfg(not(target_arch = "wasm32"))]
const NATIVE_DEFAULT_VIEWPORT_HEIGHT_PX: f32 = 720.0;
const DEFAULT_DEVICE_PIXEL_RATIO: f32 = 1.0;

#[cfg(any(test, target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, PartialEq)]
struct BrowserViewportValues {
    width: Option<f64>,
    height: Option<f64>,
    device_pixel_ratio: Option<f64>,
}

#[cfg(any(test, target_arch = "wasm32"))]
impl BrowserViewportValues {
    fn unavailable() -> Self {
        Self {
            width: None,
            height: None,
            device_pixel_ratio: None,
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn browser_viewport_values() -> BrowserViewportValues {
    let Some(window) = window() else {
        return BrowserViewportValues::unavailable();
    };

    BrowserViewportValues {
        width: window.inner_width().ok().and_then(|value| value.as_f64()),
        height: window.inner_height().ok().and_then(|value| value.as_f64()),
        device_pixel_ratio: Some(window.device_pixel_ratio()),
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
fn viewport_dimensions_from_browser_values(
    values: BrowserViewportValues,
    fallback_width: f32,
    fallback_height: f32,
) -> (f32, f32) {
    let width = values.width.unwrap_or(f64::from(fallback_width)) as f32;
    let height = values.height.unwrap_or(f64::from(fallback_height)) as f32;

    (width, height)
}

#[cfg(any(test, target_arch = "wasm32"))]
fn device_pixel_ratio_from_browser_values(values: BrowserViewportValues) -> f32 {
    values
        .device_pixel_ratio
        .unwrap_or(f64::from(DEFAULT_DEVICE_PIXEL_RATIO)) as f32
}

/// Dioxus signal-backed viewport provider for component/layout adapters.
///
/// Portable viewport facts and validation live in `crate::traits`; this type owns
/// the Dioxus signal shell needed by reactive render paths.
#[derive(Clone)]
pub struct SignalViewportProvider {
    dimensions: Signal<(f32, f32)>,
}

impl SignalViewportProvider {
    /// Create a new signal-based viewport provider.
    ///
    /// This compatibility constructor preserves existing behavior. Use
    /// [`SignalViewportProvider::try_new`] when invalid viewport facts must be rejected.
    pub fn new(initial: (f32, f32)) -> Self {
        Self {
            dimensions: Signal::new(initial),
        }
    }

    /// Create a new signal-based viewport provider from validated portable facts.
    pub fn try_new(initial: (f32, f32)) -> Result<Self, crate::traits::ViewportFactsError> {
        let facts =
            crate::traits::ViewportFacts::new(initial.0, initial.1, DEFAULT_DEVICE_PIXEL_RATIO)?;
        Ok(Self::new(facts.dimensions()))
    }

    /// Update the viewport dimensions.
    ///
    /// This compatibility setter preserves existing behavior. Use
    /// [`SignalViewportProvider::try_set_dimensions`] when invalid facts must be rejected.
    pub fn set_dimensions(&mut self, width: f32, height: f32) {
        self.dimensions.set((width, height));
    }

    /// Update the viewport dimensions after validating portable facts.
    pub fn try_set_dimensions(
        &mut self,
        width: f32,
        height: f32,
    ) -> Result<(), crate::traits::ViewportFactsError> {
        let facts = crate::traits::ViewportFacts::new(width, height, DEFAULT_DEVICE_PIXEL_RATIO)?;
        self.dimensions.set(facts.dimensions());
        Ok(())
    }

    /// Get the underlying signal for reactive subscriptions.
    pub fn signal(&self) -> Signal<(f32, f32)> {
        self.dimensions
    }
}

impl ViewportProvider for SignalViewportProvider {
    fn get_dimensions(&self) -> (f32, f32) {
        *self.dimensions.read()
    }
}

/// Browser-backed viewport provider owned by the layout shell.
///
/// Portable viewport facts and classification remain in `crate::traits`; this
/// provider only captures browser dimensions and forwards explicit facts.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Default)]
pub struct WebViewportProvider;

#[cfg(target_arch = "wasm32")]
impl ViewportProvider for WebViewportProvider {
    fn get_dimensions(&self) -> (f32, f32) {
        viewport_dimensions_from_browser_values(
            browser_viewport_values(),
            WEB_PROVIDER_FALLBACK_VIEWPORT_WIDTH_PX,
            WEB_PROVIDER_FALLBACK_VIEWPORT_HEIGHT_PX,
        )
    }

    fn device_pixel_ratio(&self) -> f32 {
        device_pixel_ratio_from_browser_values(browser_viewport_values())
    }
}

/// Get the current viewport dimensions
///
/// Returns (width, height) as f32 values.
/// On WASM, reads from the browser window.
/// On native, returns reasonable defaults.
#[cfg(target_arch = "wasm32")]
pub fn get_viewport_dimensions() -> (f32, f32) {
    viewport_dimensions_from_browser_values(
        browser_viewport_values(),
        WINDOW_FALLBACK_VIEWPORT_WIDTH_PX,
        WINDOW_FALLBACK_VIEWPORT_HEIGHT_PX,
    )
}

/// For non-WASM builds, return screen-friendly defaults
#[cfg(not(target_arch = "wasm32"))]
pub fn get_viewport_dimensions() -> (f32, f32) {
    // Return screen-friendly defaults for initial render
    (
        NATIVE_DEFAULT_VIEWPORT_WIDTH_PX,
        NATIVE_DEFAULT_VIEWPORT_HEIGHT_PX,
    )
}

/// Get device pixel ratio for high-DPI displays
#[cfg(target_arch = "wasm32")]
pub fn get_device_pixel_ratio() -> f32 {
    device_pixel_ratio_from_browser_values(browser_viewport_values())
}

/// For non-WASM builds, return default pixel ratio
#[cfg(not(target_arch = "wasm32"))]
pub fn get_device_pixel_ratio() -> f32 {
    DEFAULT_DEVICE_PIXEL_RATIO
}

/// Legacy trait-helper dimensions retained for compatibility.
///
/// New code should use [`get_viewport_dimensions`] for layout shell behavior or
/// explicit `crate::traits::ViewportFacts`/`ViewportProvider` values for pure decisions.
pub fn get_legacy_viewport_dimensions() -> (f32, f32) {
    #[cfg(target_arch = "wasm32")]
    {
        WebViewportProvider.get_dimensions()
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        crate::traits::FixedViewportProvider::default().get_dimensions()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AVAILABLE_WIDTH_VALUE: f64 = 1440.0;
    const AVAILABLE_HEIGHT_VALUE: f64 = 900.0;
    const AVAILABLE_DEVICE_PIXEL_RATIO: f64 = 2.0;
    const EXPECTED_AVAILABLE_WIDTH_PX: f32 = 1440.0;
    const EXPECTED_AVAILABLE_HEIGHT_PX: f32 = 900.0;
    const EXPECTED_AVAILABLE_DEVICE_PIXEL_RATIO: f32 = 2.0;

    #[test]
    fn browser_viewport_values_preserve_available_dimensions() {
        let values = BrowserViewportValues {
            width: Some(AVAILABLE_WIDTH_VALUE),
            height: Some(AVAILABLE_HEIGHT_VALUE),
            device_pixel_ratio: Some(AVAILABLE_DEVICE_PIXEL_RATIO),
        };

        let dimensions = viewport_dimensions_from_browser_values(
            values,
            WEB_PROVIDER_FALLBACK_VIEWPORT_WIDTH_PX,
            WEB_PROVIDER_FALLBACK_VIEWPORT_HEIGHT_PX,
        );
        let device_pixel_ratio = device_pixel_ratio_from_browser_values(values);

        assert_eq!(
            dimensions,
            (EXPECTED_AVAILABLE_WIDTH_PX, EXPECTED_AVAILABLE_HEIGHT_PX)
        );
        assert_eq!(device_pixel_ratio, EXPECTED_AVAILABLE_DEVICE_PIXEL_RATIO);
    }

    #[test]
    fn browser_viewport_values_use_fallbacks_when_unavailable() {
        let values = BrowserViewportValues::unavailable();

        let dimensions = viewport_dimensions_from_browser_values(
            values,
            WEB_PROVIDER_FALLBACK_VIEWPORT_WIDTH_PX,
            WEB_PROVIDER_FALLBACK_VIEWPORT_HEIGHT_PX,
        );
        let device_pixel_ratio = device_pixel_ratio_from_browser_values(values);

        assert_eq!(
            dimensions,
            (
                WEB_PROVIDER_FALLBACK_VIEWPORT_WIDTH_PX,
                WEB_PROVIDER_FALLBACK_VIEWPORT_HEIGHT_PX,
            )
        );
        assert_eq!(device_pixel_ratio, DEFAULT_DEVICE_PIXEL_RATIO);
    }
}
