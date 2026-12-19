//! Pure viewport facts and provider trait.
//!
//! Provides deterministic viewport fact validation and breakpoint classification
//! over explicit dimensions and device-pixel-ratio values. Browser acquisition
//! and Dioxus signal wiring live in layout/provider shell modules.

mod checks;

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

/// Named CSS-pixel dimensions; callers cannot swap width and height by position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportDimensions {
    pub width: f32,
    pub height: f32,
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
        dimensions: ViewportDimensions,
        device_pixel_ratio: f32,
    ) -> Result<Self, ViewportFactsError> {
        checks::validate_positive_finite_width(dimensions.width)?;
        checks::validate_positive_finite_height(dimensions.height)?;
        checks::validate_positive_finite_device_pixel_ratio(device_pixel_ratio)?;

        Ok(Self {
            width: dimensions.width,
            height: dimensions.height,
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

    /// Dimensions for tuple-based layout and signal adapters.
    pub fn dimensions(self) -> (f32, f32) {
        (self.width, self.height)
    }

    /// Portable viewport class for layout decisions.
    pub fn viewport_class(self) -> ViewportClass {
        viewport_class_for_width(self.width)
    }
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
    fn device_pixel_ratio(&self) -> f32;
}

/// Validated facts and classifications derived from a viewport provider.
pub trait ViewportProviderExt: ViewportProvider {
    /// Build validated portable facts for reusable layout decisions.
    fn viewport_facts(&self) -> Result<ViewportFacts, ViewportFactsError>;

    /// Get the portable viewport class.
    fn viewport_class(&self) -> Result<ViewportClass, ViewportFactsError>;

    /// Check if the viewport is considered "mobile" size.
    fn is_mobile(&self) -> bool;

    /// Check if the viewport is considered "tablet" size.
    fn is_tablet(&self) -> bool;

    /// Check if the viewport is considered "desktop" size.
    fn is_desktop(&self) -> bool;
}

impl<T: ViewportProvider> ViewportProviderExt for T {
    fn viewport_facts(&self) -> Result<ViewportFacts, ViewportFactsError> {
        let (width, height) = self.get_dimensions();
        ViewportFacts::new(ViewportDimensions { width, height }, self.device_pixel_ratio())
    }

    fn viewport_class(&self) -> Result<ViewportClass, ViewportFactsError> {
        self.viewport_facts().map(ViewportFacts::viewport_class)
    }

    fn is_mobile(&self) -> bool {
        matches!(self.viewport_class(), Ok(ViewportClass::Mobile))
    }

    fn is_tablet(&self) -> bool {
        matches!(self.viewport_class(), Ok(ViewportClass::Tablet))
    }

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
    /// Call [`FixedViewportProvider::try_new`] to reject invalid dimensions.
    pub fn new(dimensions: ViewportDimensions) -> Self {
        Self {
            width: dimensions.width,
            height: dimensions.height,
            dpr: DEFAULT_DEVICE_PIXEL_RATIO,
        }
    }

    /// Create a new fixed viewport provider from validated portable facts.
    pub fn try_new(dimensions: ViewportDimensions) -> Result<Self, ViewportFactsError> {
        let facts = ViewportFacts::new(dimensions, DEFAULT_DEVICE_PIXEL_RATIO)?;
        Ok(Self::from_facts(facts))
    }

    /// Create with a specific device pixel ratio.
    ///
    /// Call [`FixedViewportProvider::try_with_dpr`] to reject invalid ratios.
    pub fn with_dpr(mut self, dpr: f32) -> Self {
        self.dpr = dpr;
        self
    }

    /// Create with a validated device pixel ratio.
    pub fn try_with_dpr(mut self, dpr: f32) -> Result<Self, ViewportFactsError> {
        let facts = ViewportFacts::new(
            ViewportDimensions {
                width: self.width,
                height: self.height,
            },
            dpr,
        )?;
        self.dpr = facts.device_pixel_ratio();
        Ok(self)
    }

    /// Return validated portable facts for this fixed viewport.
    pub fn facts(self) -> Result<ViewportFacts, ViewportFactsError> {
        ViewportFacts::new(
            ViewportDimensions {
                width: self.width,
                height: self.height,
            },
            self.dpr,
        )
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
        Self::new(ViewportDimensions {
            width: DEFAULT_VIEWPORT_WIDTH_PX,
            height: DEFAULT_VIEWPORT_HEIGHT_PX,
        })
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
mod tests;
