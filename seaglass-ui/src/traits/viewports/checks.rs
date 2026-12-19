//! Positive finite checks for viewport facts and device-pixel-ratio values.

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "floating-point finite validation is not available through a stable const API"
    )
)]
pub(super) fn validate_positive_finite_width(width: f32) -> Result<(), super::ViewportFactsError> {
    if width.is_finite() && width > 0.0 {
        return Ok(());
    }

    Err(super::ViewportFactsError::InvalidWidth(width))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "floating-point finite validation is not available through a stable const API"
    )
)]
pub(super) fn validate_positive_finite_height(height: f32) -> Result<(), super::ViewportFactsError> {
    if height.is_finite() && height > 0.0 {
        return Ok(());
    }

    Err(super::ViewportFactsError::InvalidHeight(height))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "floating-point finite validation is not available through a stable const API"
    )
)]
pub(super) fn validate_positive_finite_device_pixel_ratio(
    device_pixel_ratio: f32,
) -> Result<(), super::ViewportFactsError> {
    if device_pixel_ratio.is_finite() && device_pixel_ratio > 0.0 {
        return Ok(());
    }

    Err(super::ViewportFactsError::InvalidDevicePixelRatio(
        device_pixel_ratio,
    ))
}
