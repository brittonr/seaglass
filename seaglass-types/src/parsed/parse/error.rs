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
