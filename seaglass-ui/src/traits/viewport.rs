//! Pure viewport facts and provider trait.
//!
//! Provides deterministic viewport fact validation and breakpoint classification
//! over explicit dimensions and device-pixel-ratio values. Browser acquisition
//! and Dioxus signal wiring live in layout/provider shell modules.

const MOBILE_MAX_WIDTH_PX: f32 = 768.0;
const DESKTOP_MIN_WIDTH_PX: f32 = 1024.0;
const DEFAULT_VIEWPORT_WIDTH_PX: f32 = 1024.0;
const DEFAULT_VIEWPORT_HEIGHT_PX: f32 = 768.0;
const DEFAULT_DEVICE_PIXEL_RATIO: f32 = 1.0;

/// Portable viewport classification derived from validated viewport facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewportClass {
    /// Width is below the mobile breakpoint.
    Mobile,
    /// Width is at least the mobile breakpoint and below the desktop breakpoint.
    Tablet,
    /// Width is at least the desktop breakpoint.
    Desktop,
}

/// Structured error for invalid portable viewport facts.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ViewportFactsError {
    /// Width must be finite and positive.
    #[error("viewport width must be finite and positive, got {0}")]
    InvalidWidth(f32),
    /// Height must be finite and positive.
    #[error("viewport height must be finite and positive, got {0}")]
    InvalidHeight(f32),
    /// Device pixel ratio must be finite and positive.
    #[error("viewport device pixel ratio must be finite and positive, got {0}")]
    InvalidDevicePixelRatio(f32),
}

/// Portable viewport facts used by reusable trait logic before any Dioxus adapter runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportFacts {
    width: f32,
    height: f32,
    device_pixel_ratio: f32,
}

impl ViewportFacts {
    /// Create validated viewport facts without any rendering framework setup.
    pub fn new(
        width: f32,
        height: f32,
        device_pixel_ratio: f32,
    ) -> Result<Self, ViewportFactsError> {
        validate_positive_finite_width(width)?;
        validate_positive_finite_height(height)?;
        validate_positive_finite_device_pixel_ratio(device_pixel_ratio)?;

        Ok(Self {
            width,
            height,
            device_pixel_ratio,
        })
    }

    /// Width in CSS pixels.
    pub fn width(self) -> f32 {
        self.width
    }

    /// Height in CSS pixels.
    pub fn height(self) -> f32 {
        self.height
    }

    /// Device pixel ratio for high-DPI displays.
    pub fn device_pixel_ratio(self) -> f32 {
        self.device_pixel_ratio
    }

    /// `(width, height)` tuple retained for compatibility with existing providers.
    pub fn dimensions(self) -> (f32, f32) {
        (self.width, self.height)
    }

    /// Portable viewport class for layout decisions.
    pub fn viewport_class(self) -> ViewportClass {
        viewport_class_for_width(self.width)
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "floating-point finite validation is not available through a stable const API"
    )
)]
fn validate_positive_finite_width(width: f32) -> Result<(), ViewportFactsError> {
    if width.is_finite() && width > 0.0 {
        return Ok(());
    }

    Err(ViewportFactsError::InvalidWidth(width))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "floating-point finite validation is not available through a stable const API"
    )
)]
fn validate_positive_finite_height(height: f32) -> Result<(), ViewportFactsError> {
    if height.is_finite() && height > 0.0 {
        return Ok(());
    }

    Err(ViewportFactsError::InvalidHeight(height))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "floating-point finite validation is not available through a stable const API"
    )
)]
fn validate_positive_finite_device_pixel_ratio(
    device_pixel_ratio: f32,
) -> Result<(), ViewportFactsError> {
    if device_pixel_ratio.is_finite() && device_pixel_ratio > 0.0 {
        return Ok(());
    }

    Err(ViewportFactsError::InvalidDevicePixelRatio(
        device_pixel_ratio,
    ))
}

const fn viewport_class_for_width(width: f32) -> ViewportClass {
    if width < MOBILE_MAX_WIDTH_PX {
        return ViewportClass::Mobile;
    }

    if width < DESKTOP_MIN_WIDTH_PX {
        return ViewportClass::Tablet;
    }

    ViewportClass::Desktop
}

/// Trait for explicit viewport dimension providers.
///
/// This trait abstracts reusable viewport facts from their source. Providers
/// may be fixed test values or shell adapters, but classification remains a
/// pure decision over returned dimensions and device-pixel-ratio.
pub trait ViewportProvider: Clone + 'static {
    /// Get the current viewport dimensions (width, height) in pixels.
    fn get_dimensions(&self) -> (f32, f32);

    /// Get the device pixel ratio (for high-DPI displays).
    ///
    /// Default implementation returns the standard CSS pixel ratio.
    fn device_pixel_ratio(&self) -> f32 {
        DEFAULT_DEVICE_PIXEL_RATIO
    }

    /// Build validated portable facts for reusable layout decisions.
    fn viewport_facts(&self) -> Result<ViewportFacts, ViewportFactsError> {
        let (width, height) = self.get_dimensions();
        ViewportFacts::new(width, height, self.device_pixel_ratio())
    }

    /// Get the portable viewport class.
    fn viewport_class(&self) -> Result<ViewportClass, ViewportFactsError> {
        self.viewport_facts().map(ViewportFacts::viewport_class)
    }

    /// Check if the viewport is considered "mobile" size.
    fn is_mobile(&self) -> bool {
        matches!(self.viewport_class(), Ok(ViewportClass::Mobile))
    }

    /// Check if the viewport is considered "tablet" size.
    fn is_tablet(&self) -> bool {
        matches!(self.viewport_class(), Ok(ViewportClass::Tablet))
    }

    /// Check if the viewport is considered "desktop" size.
    fn is_desktop(&self) -> bool {
        matches!(self.viewport_class(), Ok(ViewportClass::Desktop))
    }
}

/// Fixed-size viewport provider for testing or fixed-size containers
#[derive(Clone, Copy)]
pub struct FixedViewportProvider {
    width: f32,
    height: f32,
    dpr: f32,
}

impl FixedViewportProvider {
    /// Create a new fixed viewport provider.
    ///
    /// This compatibility constructor preserves existing behavior. Use
    /// [`FixedViewportProvider::try_new`] when invalid viewport facts must be rejected.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            dpr: DEFAULT_DEVICE_PIXEL_RATIO,
        }
    }

    /// Create a new fixed viewport provider from validated portable facts.
    pub fn try_new(width: f32, height: f32) -> Result<Self, ViewportFactsError> {
        let facts = ViewportFacts::new(width, height, DEFAULT_DEVICE_PIXEL_RATIO)?;
        Ok(Self::from_facts(facts))
    }

    /// Create with a specific device pixel ratio.
    ///
    /// This compatibility constructor preserves existing behavior. Use
    /// [`FixedViewportProvider::try_with_dpr`] when invalid viewport facts must be rejected.
    pub fn with_dpr(mut self, dpr: f32) -> Self {
        self.dpr = dpr;
        self
    }

    /// Create with a validated device pixel ratio.
    pub fn try_with_dpr(mut self, dpr: f32) -> Result<Self, ViewportFactsError> {
        let facts = ViewportFacts::new(self.width, self.height, dpr)?;
        self.dpr = facts.device_pixel_ratio();
        Ok(self)
    }

    /// Return validated portable facts for this fixed viewport.
    pub fn facts(self) -> Result<ViewportFacts, ViewportFactsError> {
        ViewportFacts::new(self.width, self.height, self.dpr)
    }

    fn from_facts(facts: ViewportFacts) -> Self {
        Self {
            width: facts.width(),
            height: facts.height(),
            dpr: facts.device_pixel_ratio(),
        }
    }
}

impl Default for FixedViewportProvider {
    fn default() -> Self {
        Self::new(DEFAULT_VIEWPORT_WIDTH_PX, DEFAULT_VIEWPORT_HEIGHT_PX)
    }
}

impl ViewportProvider for FixedViewportProvider {
    fn get_dimensions(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    fn device_pixel_ratio(&self) -> f32 {
        self.dpr
    }
}

/// Viewport change callback type
pub type ViewportChangeCallback = Box<dyn Fn((f32, f32)) + Send + Sync>;

#[cfg(test)]
mod tests {
    use super::*;

    const MOBILE_WIDTH_PX: f32 = 480.0;
    const TABLET_WIDTH_PX: f32 = 800.0;
    const DESKTOP_WIDTH_PX: f32 = 1280.0;
    const TEST_HEIGHT_PX: f32 = 720.0;
    const TEST_DEVICE_PIXEL_RATIO: f32 = 2.0;
    const ZERO_WIDTH_PX: f32 = 0.0;
    const NEGATIVE_WIDTH_PX: f32 = -1.0;
    const NAN_WIDTH_PX: f32 = f32::NAN;
    const INFINITE_WIDTH_PX: f32 = f32::INFINITY;
    const ZERO_HEIGHT_PX: f32 = 0.0;
    const NEGATIVE_HEIGHT_PX: f32 = -1.0;
    const NAN_HEIGHT_PX: f32 = f32::NAN;
    const INFINITE_HEIGHT_PX: f32 = f32::INFINITY;
    const ZERO_DEVICE_PIXEL_RATIO: f32 = 0.0;
    const NEGATIVE_DEVICE_PIXEL_RATIO: f32 = -1.0;
    const NAN_DEVICE_PIXEL_RATIO: f32 = f32::NAN;
    const INFINITE_DEVICE_PIXEL_RATIO: f32 = f32::INFINITY;

    #[test]
    fn viewport_facts_classify_valid_dimensions() {
        let mobile =
            ViewportFacts::new(MOBILE_WIDTH_PX, TEST_HEIGHT_PX, DEFAULT_DEVICE_PIXEL_RATIO)
                .expect("mobile viewport facts should be valid");
        let tablet =
            ViewportFacts::new(TABLET_WIDTH_PX, TEST_HEIGHT_PX, DEFAULT_DEVICE_PIXEL_RATIO)
                .expect("tablet viewport facts should be valid");
        let desktop =
            ViewportFacts::new(DESKTOP_WIDTH_PX, TEST_HEIGHT_PX, DEFAULT_DEVICE_PIXEL_RATIO)
                .expect("desktop viewport facts should be valid");

        assert_eq!(mobile.viewport_class(), ViewportClass::Mobile);
        assert_eq!(tablet.viewport_class(), ViewportClass::Tablet);
        assert_eq!(desktop.viewport_class(), ViewportClass::Desktop);
    }

    #[test]
    fn fixed_viewport_provider_exposes_valid_portable_facts() {
        let provider = FixedViewportProvider::try_new(TABLET_WIDTH_PX, TEST_HEIGHT_PX)
            .expect("fixed viewport facts should be valid")
            .try_with_dpr(TEST_DEVICE_PIXEL_RATIO)
            .expect("device pixel ratio should be valid");

        let facts = provider
            .viewport_facts()
            .expect("provider viewport facts should be valid");

        assert_eq!(facts.dimensions(), (TABLET_WIDTH_PX, TEST_HEIGHT_PX));
        assert_eq!(facts.device_pixel_ratio(), TEST_DEVICE_PIXEL_RATIO);
        assert!(provider.is_tablet());
        assert!(!provider.is_mobile());
        assert!(!provider.is_desktop());
    }

    #[test]
    fn viewport_facts_reject_invalid_dimensions() {
        assert_invalid_width(ZERO_WIDTH_PX);
        assert_invalid_width(NEGATIVE_WIDTH_PX);
        assert_invalid_width(NAN_WIDTH_PX);
        assert_invalid_width(INFINITE_WIDTH_PX);
        assert_invalid_height(ZERO_HEIGHT_PX);
        assert_invalid_height(NEGATIVE_HEIGHT_PX);
        assert_invalid_height(NAN_HEIGHT_PX);
        assert_invalid_height(INFINITE_HEIGHT_PX);
        assert_invalid_device_pixel_ratio(ZERO_DEVICE_PIXEL_RATIO);
        assert_invalid_device_pixel_ratio(NEGATIVE_DEVICE_PIXEL_RATIO);
        assert_invalid_device_pixel_ratio(NAN_DEVICE_PIXEL_RATIO);
        assert_invalid_device_pixel_ratio(INFINITE_DEVICE_PIXEL_RATIO);
    }

    fn assert_invalid_width(width: f32) {
        let error = ViewportFacts::new(width, TEST_HEIGHT_PX, DEFAULT_DEVICE_PIXEL_RATIO)
            .expect_err("invalid width should fail explicitly");

        assert!(matches!(
            error,
            ViewportFactsError::InvalidWidth(value) if invalid_values_match(value, width)
        ));
    }

    fn assert_invalid_height(height: f32) {
        let error = ViewportFacts::new(TABLET_WIDTH_PX, height, DEFAULT_DEVICE_PIXEL_RATIO)
            .expect_err("invalid height should fail explicitly");

        assert!(matches!(
            error,
            ViewportFactsError::InvalidHeight(value) if invalid_values_match(value, height)
        ));
    }

    fn assert_invalid_device_pixel_ratio(device_pixel_ratio: f32) {
        let error = ViewportFacts::new(TABLET_WIDTH_PX, TEST_HEIGHT_PX, device_pixel_ratio)
            .expect_err("invalid device pixel ratio should fail explicitly");

        assert!(matches!(
            error,
            ViewportFactsError::InvalidDevicePixelRatio(value)
                if invalid_values_match(value, device_pixel_ratio)
        ));
    }

    fn invalid_values_match(actual: f32, expected: f32) -> bool {
        if expected.is_nan() {
            return actual.is_nan();
        }

        actual == expected
    }

    #[test]
    fn invalid_fixed_viewport_provider_returns_structured_error() {
        let provider = FixedViewportProvider::new(NEGATIVE_WIDTH_PX, TEST_HEIGHT_PX);

        let error = provider
            .viewport_facts()
            .expect_err("invalid provider facts should be rejected");

        assert_eq!(error, ViewportFactsError::InvalidWidth(NEGATIVE_WIDTH_PX));
        assert!(!provider.is_mobile());
        assert!(!provider.is_tablet());
        assert!(!provider.is_desktop());
    }
}
