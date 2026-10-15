//! Compatibility path for validation-tag color policy.
//!
//! Validation tag facts stay presentation-neutral. New callers must use the
//! `seaglass-ui-model` owner directly.

pub use seaglass_ui_model::{
    ValidationTagColorPolicy as TagColorConfig, ValidationTagColorPolicyError,
};
