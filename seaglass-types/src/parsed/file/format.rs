//! ParsedFileFormat — file format parsed from a string.
//!
//! Independent of the `FileFormat` enum in seaglass-fileio to avoid
//! adding that dependency to seaglass-types. Conversion traits live
//! in the consuming crates.

use super::ParseError;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// A file format parsed from a string at deserialization time.
/// Replaces the raw `String` fields in `IoConfig`.
impl Default for ParsedFileFormat {
    fn default() -> Self {
        Self::Csv
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ParsedFileFormat {
    Csv,
    Excel,
    Parquet,
    Json,
    Arrow,
    Xml,
}

impl ParsedFileFormat {
    /// Get the string representation of this file format.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Csv => "csv",
            Self::Excel => "excel",
            Self::Parquet => "parquet",
            Self::Json => "json",
            Self::Arrow => "arrow",
            Self::Xml => "xml",
        }
    }
}

impl FromStr for ParsedFileFormat {
    type Err = ParseError;

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "Rust trait methods and lowercase String allocation are not const on the pinned compiler"
        )
    )]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "csv" => Ok(Self::Csv),
            "excel" | "xlsx" | "xls" => Ok(Self::Excel),
            "parquet" => Ok(Self::Parquet),
            "json" => Ok(Self::Json),
            "arrow" => Ok(Self::Arrow),
            "xml" => Ok(Self::Xml),
            _ => Err(ParseError::InvalidFormat {
                field: "file_format",
                value: s.to_string(),
            }),
        }
    }
}

impl fmt::Display for ParsedFileFormat {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "Rust formatting trait methods cannot be declared const on the pinned compiler"
        )
    )]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Csv => "csv",
            Self::Excel => "excel",
            Self::Parquet => "parquet",
            Self::Json => "json",
            Self::Arrow => "arrow",
            Self::Xml => "xml",
        };
        f.write_str(s)
    }
}

impl Serialize for ParsedFileFormat {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for ParsedFileFormat {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}
