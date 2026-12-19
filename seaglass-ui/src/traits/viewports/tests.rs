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
    let mobile = ViewportFacts::new(
        ViewportDimensions {
            width: MOBILE_WIDTH_PX,
            height: TEST_HEIGHT_PX,
        },
        DEFAULT_DEVICE_PIXEL_RATIO,
    )
    .expect("mobile viewport facts should be valid");
    let tablet = ViewportFacts::new(
        ViewportDimensions {
            width: TABLET_WIDTH_PX,
            height: TEST_HEIGHT_PX,
        },
        DEFAULT_DEVICE_PIXEL_RATIO,
    )
    .expect("tablet viewport facts should be valid");
    let desktop = ViewportFacts::new(
        ViewportDimensions {
            width: DESKTOP_WIDTH_PX,
            height: TEST_HEIGHT_PX,
        },
        DEFAULT_DEVICE_PIXEL_RATIO,
    )
    .expect("desktop viewport facts should be valid");

    assert_eq!(mobile.viewport_class(), ViewportClass::Mobile);
    assert_eq!(tablet.viewport_class(), ViewportClass::Tablet);
    assert_eq!(desktop.viewport_class(), ViewportClass::Desktop);
}

#[test]
fn fixed_viewport_provider_exposes_valid_portable_facts() {
    let provider = FixedViewportProvider::try_new(ViewportDimensions {
        width: TABLET_WIDTH_PX,
        height: TEST_HEIGHT_PX,
    })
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
    let error = ViewportFacts::new(
        ViewportDimensions {
            width,
            height: TEST_HEIGHT_PX,
        },
        DEFAULT_DEVICE_PIXEL_RATIO,
    )
    .expect_err("invalid width should fail explicitly");

    assert!(matches!(
        error,
        ViewportFactsError::InvalidWidth(value) if invalid_values_match(InvalidValueComparison {
            actual: value,
            expected: width,
        })
    ));
}

fn assert_invalid_height(height: f32) {
    let error = ViewportFacts::new(
        ViewportDimensions {
            width: TABLET_WIDTH_PX,
            height,
        },
        DEFAULT_DEVICE_PIXEL_RATIO,
    )
    .expect_err("invalid height should fail explicitly");

    assert!(matches!(
        error,
        ViewportFactsError::InvalidHeight(value) if invalid_values_match(InvalidValueComparison {
            actual: value,
            expected: height,
        })
    ));
}

fn assert_invalid_device_pixel_ratio(device_pixel_ratio: f32) {
    let error = ViewportFacts::new(
        ViewportDimensions {
            width: TABLET_WIDTH_PX,
            height: TEST_HEIGHT_PX,
        },
        device_pixel_ratio,
    )
    .expect_err("invalid device pixel ratio should fail explicitly");

    assert!(matches!(
        error,
        ViewportFactsError::InvalidDevicePixelRatio(value)
            if invalid_values_match(InvalidValueComparison {
                actual: value,
                expected: device_pixel_ratio,
            })
    ));
}

struct InvalidValueComparison {
    actual: f32,
    expected: f32,
}

fn invalid_values_match(comparison: InvalidValueComparison) -> bool {
    if comparison.expected.is_nan() {
        return comparison.actual.is_nan();
    }

    comparison.actual == comparison.expected
}

#[test]
fn invalid_fixed_viewport_provider_returns_structured_error() {
    let provider = FixedViewportProvider::new(ViewportDimensions {
        width: NEGATIVE_WIDTH_PX,
        height: TEST_HEIGHT_PX,
    });

    let error = provider
        .viewport_facts()
        .expect_err("invalid provider facts should be rejected");

    assert_eq!(error, ViewportFactsError::InvalidWidth(NEGATIVE_WIDTH_PX));
    assert!(!provider.is_mobile());
    assert!(!provider.is_tablet());
    assert!(!provider.is_desktop());
}
