//! Validation trait for configuration types.

use crate::common_errors::CommonError;

/// Trait for types that can self-validate.
pub trait Validate {
    /// Validate the configuration, returning CommonError on failure.
    fn validate(&self) -> Result<(), CommonError>;
}
