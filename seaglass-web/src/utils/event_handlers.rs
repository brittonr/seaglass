//! Reusable event handler utilities for Dioxus forms.

/// Validation helper functions from the display-model owner crate.
///
/// Re-export kept for backward compatibility — call sites that import
/// `event_handlers::validators::required` etc. continue to work.
#[allow(unused_imports)]
pub use seaglass_display_model::input_validators as validators;

/// Pure function to apply numeric bounds to a value from the display-model owner crate.
#[allow(unused_imports)]
pub use seaglass_display_model::input_validators::apply_numeric_bounds;
