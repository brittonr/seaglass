//! Functional core: strongly-typed data types for casting operations
//!
//! Tiger Style: Replace stringly-typed APIs with enums for compile-time safety.
//! This module provides the `CastDataType` enum to replace string-based type
//! matching in conditional casting operations.

use polars::prelude::DataType;
use std::str::FromStr;

/// Error returned when parsing an invalid cast data type string
#[derive(thiserror::Error, Debug, Clone, PartialEq)]
#[error(
    "Unknown cast data type: '{0}'. Valid types are: String, Int32, Int64, Float32, Float64, Boolean, Date"
)]
pub struct ParseCastDataTypeError(pub String);

/// Data types supported for casting operations.
///
/// Tiger Style: Use enums instead of stringly-typed APIs.
/// This enum provides compile-time safety for type casting operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum CastDataType {
    /// String/text data type
    String,
    /// 32-bit signed integer
    Int32,
    /// 64-bit signed integer
    Int64,
    /// 32-bit floating point
    Float32,
    /// 64-bit floating point
    Float64,
    /// Boolean (true/false)
    Boolean,
    /// Date (without time)
    Date,
}

impl CastDataType {
    /// Convert to Polars DataType for use in expressions
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "cast targets are a closed stable domain shared with the serialized registry contract"
        )
    )]
    pub fn to_polars_datatype(self) -> DataType {
        match self {
            Self::String => DataType::String,
            Self::Int32 => DataType::Int32,
            Self::Int64 => DataType::Int64,
            Self::Float32 => DataType::Float32,
            Self::Float64 => DataType::Float64,
            Self::Boolean => DataType::Boolean,
            Self::Date => DataType::Date,
        }
    }

    /// Get all available cast data types
    pub fn all() -> &'static [CastDataType] {
        &[
            Self::String,
            Self::Int32,
            Self::Int64,
            Self::Float32,
            Self::Float64,
            Self::Boolean,
            Self::Date,
        ]
    }

    /// Get all type names as strings (for UI dropdowns, error messages, etc.)
    pub fn all_names() -> &'static [&'static str] {
        &[
            "String", "Int32", "Int64", "Float32", "Float64", "Boolean", "Date",
        ]
    }
}

impl std::fmt::Display for CastDataType {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
        )
    )]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let type_string = match self {
            Self::String => "String",
            Self::Int32 => "Int32",
            Self::Int64 => "Int64",
            Self::Float32 => "Float32",
            Self::Float64 => "Float64",
            Self::Boolean => "Boolean",
            Self::Date => "Date",
        };
        write!(f, "{type_string}")
    }
}

impl FromStr for CastDataType {
    type Err = ParseCastDataTypeError;

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
        )
    )]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "String" => Ok(Self::String),
            "Int32" => Ok(Self::Int32),
            "Int64" => Ok(Self::Int64),
            "Float32" => Ok(Self::Float32),
            "Float64" => Ok(Self::Float64),
            "Boolean" => Ok(Self::Boolean),
            "Date" => Ok(Self::Date),
            _ => Err(ParseCastDataTypeError(s.to_string())),
        }
    }
}

impl From<CastDataType> for DataType {
    fn from(cast_type: CastDataType) -> Self {
        cast_type.to_polars_datatype()
    }
}
