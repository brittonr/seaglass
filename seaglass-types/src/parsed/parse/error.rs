//! Shared error type for parsing failures in foundation types.

use thiserror::Error;

/// Error returned when a string cannot be parsed into a refined type.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    #[error("Empty value for {field}")]
    Empty { field: &'static str },

    #[error("Invalid format for {field}: {value}")]
    InvalidFormat { field: &'static str, value: String },
}

impl ParseError {
    /// Keep rejected inline authority out of public parse errors, including their Debug fields.
    pub(crate) fn invalid_format(field: &'static str, value: &str) -> Self {
        let value = if seaglass_kernel::pipeline::ProviderEndpointSpec::value_contains_inline_credentials(value) {
            "[redacted]".to_owned()
        } else {
            value.to_owned()
        };
        Self::InvalidFormat { field, value }
    }
}
