//! Functional core: service error type definitions
//! Common error handling utilities for service modules
//!
//! This module provides standardized error types and utilities to reduce
//! duplication across the 40+ service modules in the codebase.

use polars::prelude::PolarsError;
use thiserror::Error;

/// Common errors that occur across most service modules
#[derive(Error, Debug)]
pub enum CommonServiceError {
    #[error("Configuration error: {0}")]
    Configuration(String),

    #[error("Data access error: {0}")]
    DataAccess(String),

    #[error("Polars operation failed: {0}")]
    Polars(#[from] PolarsError),

    #[error("Service unavailable: {0}")]
    ServiceUnavailable(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Resource not found: {0}")]
    NotFound(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("I/O operation failed: {0}")]
    Io(#[from] std::io::Error),
}

/// Macro for creating service-specific error types that include common errors
///
/// # Usage
/// ```rust,ignore
/// use seaglass_types::service_errors::{define_service_error, CommonServiceError};
///
/// define_service_error!(ValidationServiceError, {
///     RuleNotFound(String) => "Rule not found: {}",
///     InvalidRule(String) => "Invalid validation rule: {}"
/// });
/// ```
#[macro_export]
macro_rules! define_service_error {
    ($name:ident, { $($tt:tt)* }) => {
        define_service_error!(@parse $name, [], $($tt)*);
    };

    // Parse unit variant
    (@parse $name:ident, [$($variants:tt)*], $variant:ident => $msg:literal $(, $($rest:tt)*)?) => {
        define_service_error!(@parse $name, [$($variants)* #[error($msg)] $variant,], $($($rest)*)?);
    };

    // Parse tuple variant
    (@parse $name:ident, [$($variants:tt)*], $variant:ident($ty:ty) => $msg:literal $(, $($rest:tt)*)?) => {
        define_service_error!(@parse $name, [$($variants)* #[error($msg)] $variant($ty),], $($($rest)*)?);
    };

    // Final case - generate the enum
    (@parse $name:ident, [$($variants:tt)*],) => {
        #[derive(thiserror::Error, Debug)]
        #[allow(dead_code)]
        pub enum $name {
            #[error(transparent)]
            Common(#[from] $crate::service_errors::CommonServiceError),

            $($variants)*
        }
    };
}

/// Convenience functions for creating common errors
impl CommonServiceError {
    /// Create a configuration error
    pub fn config(msg: impl Into<String>) -> Self {
        Self::Configuration(msg.into())
    }

    /// Create a data access error
    pub fn data_access(msg: impl Into<String>) -> Self {
        Self::DataAccess(msg.into())
    }

    /// Create an invalid input error
    pub fn invalid_input(msg: impl Into<String>) -> Self {
        Self::InvalidInput(msg.into())
    }

    /// Create a not found error
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::NotFound(msg.into())
    }

    /// Create a service unavailable error
    pub fn unavailable(msg: impl Into<String>) -> Self {
        Self::ServiceUnavailable(msg.into())
    }

    /// Create a serialization error
    pub fn serialization(msg: impl Into<String>) -> Self {
        Self::Serialization(msg.into())
    }
}

/// Result type alias for common service operations
pub type ServiceResult<T> = Result<T, CommonServiceError>;
