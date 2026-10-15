use image::GenericImageView;


/// Strings that indicate a WASM crash when found in page text.
pub const PANIC_INDICATORS: &[&str] = &[
    "panicked at",
    "unreachable",
    "Oops!",
    "wasm-bindgen",
    "RuntimeError",
];

/// Per-channel tolerance for pixel comparison.
/// Absorbs anti-aliasing noise across rendering environments.
const CHANNEL_TOLERANCE: u8 = 2;

/// Largest per-comparison threshold that still requires reviewer attention.
const MAX_REVIEWABLE_PIXEL_THRESHOLD: u32 = 100_000;

/// Check whether `text` contains any panic indicators.
/// Returns the first matching indicator, or `None`.
pub fn find_panic_indicator(text: &str) -> Option<&'static str> {
    PANIC_INDICATORS
        .iter()
        .find(|&&indicator| text.contains(indicator))
        .copied()
}

/// Pair of PNG images to compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageComparison<'a> {
    pub baseline_png: &'a [u8],
    pub capture_png: &'a [u8],
}

/// Rectangle used to crop a PNG image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Capture scope for visual report metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualCaptureKind<'a> {
    /// Full viewport/page screenshot with an explicit rationale.
    WholePage { rationale: &'a str },
    /// Region screenshot anchored to a `data-testid` and crop rectangle.
    Region { test_id: &'a str, rect: CropRect },
}

/// Paths for visual comparison artifacts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisualArtifactPaths<'a> {
    pub baseline_path: &'a str,
    pub capture_path: &'a str,
    pub diff_path: &'a str,
}

/// Review metadata for a visual comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisualComparisonMetadata<'a> {
    pub target_name: &'a str,
    pub source_test: &'a str,
    pub capture_kind: VisualCaptureKind<'a>,
    pub viewport_config: &'a str,
    pub pixel_threshold: u32,
    pub artifacts: VisualArtifactPaths<'a>,
}

/// Renderable visual diff report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisualDiffReport<'a> {
    pub metadata: VisualComparisonMetadata<'a>,
    pub differing_pixels: u32,
    pub total_pixels: u32,
}

/// Structured diagnostics for missing or unsafe visual metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisualMetadataDiagnostic {
    MissingField { field: &'static str },
    MissingWholePageRationale,
    MissingDiffArtifact,
    InvalidThreshold { threshold: u32 },
    EmptyRegion,
}

impl std::fmt::Display for VisualMetadataDiagnostic {
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingField { field } => {
                write!(formatter, "missing visual metadata field {field}")
            }
            Self::MissingWholePageRationale => {
                formatter.write_str("whole-page visual metadata missing rationale")
            }
            Self::MissingDiffArtifact => formatter.write_str("visual diff artifact path is absent"),
            Self::InvalidThreshold { threshold } => {
                write!(
                    formatter,
                    "visual threshold {threshold} is outside review bounds"
                )
            }
            Self::EmptyRegion => formatter.write_str("visual region crop has zero area"),
        }
    }
}

/// Result of a pixel-by-pixel comparison between two images.
#[derive(Debug)]
pub struct PixelDiffResult {
    /// Number of pixels that differ beyond the tolerance.
    pub differing_pixels: u32,
    /// Total number of pixels in the images.
    pub total_pixels: u32,
    /// Diff image as PNG bytes — unchanged pixels dimmed, changed pixels red.
    pub diff_image: Vec<u8>,
}

/// Errors from assertion functions.
#[derive(Debug, thiserror::Error)]
pub enum AssertionError {
    /// Failed to decode a PNG image.
    #[error("Image decode failed: {0}")]
    ImageDecode(String),

    /// The two images have different dimensions.
    #[error(
        "Dimension mismatch: baseline {baseline_w}x{baseline_h}, capture {capture_w}x{capture_h}"
    )]
    DimensionMismatch {
        baseline_w: u32,
        baseline_h: u32,
        capture_w: u32,
        capture_h: u32,
    },
}

/// Count pixels that differ between two PNG images.
///
/// Returns an error if the images have different dimensions.
/// Per-channel tolerance of 2 absorbs anti-aliasing noise.
pub fn pixel_diff(images: ImageComparison<'_>) -> Result<PixelDiffResult, AssertionError> {
    debug_assert!(!images.baseline_png.is_empty());
    debug_assert!(!images.capture_png.is_empty());

    let base_img = image::ImageReader::new(std::io::Cursor::new(images.baseline_png))
        .with_guessed_format()
        .map_err(|e| AssertionError::ImageDecode(e.to_string()))?
        .decode()
        .map_err(|e| AssertionError::ImageDecode(e.to_string()))?;

    let cap_img = image::ImageReader::new(std::io::Cursor::new(images.capture_png))
        .with_guessed_format()
        .map_err(|e| AssertionError::ImageDecode(e.to_string()))?
        .decode()
        .map_err(|e| AssertionError::ImageDecode(e.to_string()))?;

    let (bw, bh) = base_img.dimensions();
    let (cw, ch) = cap_img.dimensions();

    if bw != cw || bh != ch {
        return Err(AssertionError::DimensionMismatch {
            baseline_w: bw,
            baseline_h: bh,
            capture_w: cw,
            capture_h: ch,
        });
    }

    let mut diff_img = image::RgbaImage::new(bw, bh);
    let mut differing = 0u32;
    let total = bw.saturating_mul(bh);

    for y in 0..bh {
        for x in 0..bw {
            let bp = base_img.get_pixel(x, y);
            let cp = cap_img.get_pixel(x, y);

            let has_channel_difference =
                bp.0.iter()
                    .zip(cp.0.iter())
                    .take(3) // R, G, B — skip alpha
                    .any(|(&a, &b)| a.abs_diff(b) > CHANNEL_TOLERANCE);

            if has_channel_difference {
                differing += 1;
                // Highlight changed pixels in red
                diff_img.put_pixel(x, y, image::Rgba([255, 0, 0, 255]));
            } else {
                // Dim unchanged pixels
                let [r, g, b, a] = bp.0;
                diff_img.put_pixel(x, y, image::Rgba([r / 3, g / 3, b / 3, a]));
            }
        }
    }

    let mut png_buf = Vec::new();
    diff_img
        .write_to(&mut std::io::Cursor::new(&mut png_buf), image::ImageFormat::Png)
        .map_err(|e| AssertionError::ImageDecode(format!("diff PNG encode failed: {e}")))?;

    Ok(PixelDiffResult {
        differing_pixels: differing,
        total_pixels: total,
        diff_image: png_buf,
    })
}

/// Crop a PNG image to the specified rectangle.
///
/// Returns a new PNG image containing only the cropped region.
/// Clamps coordinates to image bounds to avoid out-of-range panics.
pub fn crop_png(png_bytes: &[u8], rect: CropRect) -> Result<Vec<u8>, AssertionError> {
    debug_assert!(!png_bytes.is_empty());
    debug_assert!(rect.width > 0);
    debug_assert!(rect.height > 0);

    let img = image::ImageReader::new(std::io::Cursor::new(png_bytes))
        .with_guessed_format()
        .map_err(|e| AssertionError::ImageDecode(e.to_string()))?
        .decode()
        .map_err(|e| AssertionError::ImageDecode(e.to_string()))?;

    let (iw, ih) = img.dimensions();
    // Clamp to image bounds
    let cx = rect.x.min(iw);
    let cy = rect.y.min(ih);
    let cw = rect.width.min(iw.saturating_sub(cx));
    let ch = rect.height.min(ih.saturating_sub(cy));

    if cw == 0 || ch == 0 {
        return Err(AssertionError::ImageDecode(format!(
            "crop region empty: ({cx},{cy}) {cw}x{ch} in {iw}x{ih} image"
        )));
    }

    let cropped = img.crop_imm(cx, cy, cw, ch);
    let mut buf = Vec::new();
    cropped
        .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
        .map_err(|e| AssertionError::ImageDecode(format!("crop PNG encode failed: {e}")))?;
    Ok(buf)
}
