//! Dynamic transformation form components.
//!
//! Tiger Style: 842-line monolithic form split into focused sub-modules.
//! Each module handles a specific concern.

mod field;
mod form;
mod helpers;
mod inputs;

pub use form::DynamicTransformationForm;
