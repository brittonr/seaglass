//! SemVer newtype — a parsed semantic version string.
//!
//! Accepts `major.minor` or `major.minor.patch` formats.

use super::ParseError;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// A parsed semantic version: major.minor or major.minor.patch.
/// AIDEV-NOTE: Default is 0.0 to support #[derive(Default)] on Pipeline.
impl Default for SemVer {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: Option<u32>,
}

impl SemVer {
    /// Create a new SemVer with major.minor (no patch).
    pub fn new(major: u32, minor: u32) -> Self {
        Self {
            major,
            minor,
            patch: None,
        }
    }

    /// Create a new SemVer with major.minor.patch.
    pub fn with_patch(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch: Some(patch),
        }
    }
}

impl FromStr for SemVer {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let parts: Vec<&str> = s.split('.').collect();
        match parts.len() {
            2 => {
                let major = parts[0]
                    .parse::<u32>()
                    .map_err(|_| ParseError::InvalidFormat {
                        field: "version",
                        value: s.to_string(),
                    })?;
                let minor = parts[1]
                    .parse::<u32>()
                    .map_err(|_| ParseError::InvalidFormat {
                        field: "version",
                        value: s.to_string(),
                    })?;
                Ok(Self::new(major, minor))
            }
            3 => {
                let major = parts[0]
                    .parse::<u32>()
                    .map_err(|_| ParseError::InvalidFormat {
                        field: "version",
                        value: s.to_string(),
                    })?;
                let minor = parts[1]
                    .parse::<u32>()
                    .map_err(|_| ParseError::InvalidFormat {
                        field: "version",
                        value: s.to_string(),
                    })?;
                let patch = parts[2]
                    .parse::<u32>()
                    .map_err(|_| ParseError::InvalidFormat {
                        field: "version",
                        value: s.to_string(),
                    })?;
                Ok(Self::with_patch(major, minor, patch))
            }
            _ => Err(ParseError::InvalidFormat {
                field: "version",
                value: s.to_string(),
            }),
        }
    }
}

impl fmt::Display for SemVer {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "Rust formatting trait methods cannot be declared const on the pinned compiler"
        )
    )]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.patch {
            Some(patch) => write!(f, "{}.{}.{}", self.major, self.minor, patch),
            None => write!(f, "{}.{}", self.major, self.minor),
        }
    }
}

impl Serialize for SemVer {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for SemVer {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}
