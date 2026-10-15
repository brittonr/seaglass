//! Functional core: CSV delimiter facts for data I/O formats.

/// CSV delimiter options for import/export format boundaries.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum CsvDelimiter {
    #[default]
    Comma,
    Semicolon,
    Tab,
    Pipe,
    Custom(char),
}

impl CsvDelimiter {
    /// Convert delimiter to byte representation for Polars.
    pub fn as_byte(&self) -> u8 {
        match self {
            Self::Comma => b',',
            Self::Semicolon => b';',
            Self::Tab => b'\t',
            Self::Pipe => b'|',
            Self::Custom(c) => *c as u8,
        }
    }

    /// Get user-friendly display name.
    pub fn display_name(&self) -> String {
        match self {
            Self::Comma => "Comma (,)".to_string(),
            Self::Semicolon => "Semicolon (;)".to_string(),
            Self::Tab => "Tab (\\t)".to_string(),
            Self::Pipe => "Pipe (|)".to_string(),
            Self::Custom(c) => format!("Custom ({c})"),
        }
    }

    /// Parse delimiter from string parameter.
    pub fn from_string(s: &str) -> Result<Self, String> {
        match s.to_lowercase().as_str() {
            "comma" | "," => Ok(Self::Comma),
            "semicolon" | ";" => Ok(Self::Semicolon),
            "tab" | "\\t" | "\t" => Ok(Self::Tab),
            "pipe" | "|" => Ok(Self::Pipe),
            value if value.len() == 1 => {
                let ch = value
                    .chars()
                    .next()
                    .ok_or_else(|| "Unexpected empty character".to_string())?;
                match ch {
                    '"' | '\'' | '\n' | '\r' => Err(format!("Invalid delimiter character: '{ch}'")),
                    _ => Ok(Self::Custom(ch)),
                }
            }
            _ => Err(format!("Invalid delimiter: '{s}'")),
        }
    }

    /// Parse delimiter with validation error types.
    pub fn from_string_common(s: &str) -> Result<Self, String> {
        match s.to_lowercase().as_str() {
            "comma" | "," => Ok(Self::Comma),
            "semicolon" | ";" => Ok(Self::Semicolon),
            "tab" | "\\t" | "\t" => Ok(Self::Tab),
            "pipe" | "|" => Ok(Self::Pipe),
            value if value.len() == 1 => {
                let ch = value
                    .chars()
                    .next()
                    .ok_or_else(|| "Expected single character, got empty string".to_string())?;
                match ch {
                    '"' | '\'' | '\n' | '\r' => Err(format!("Invalid delimiter character: '{ch}'")),
                    _ => Ok(Self::Custom(ch)),
                }
            }
            _ => Err(format!("Invalid delimiter: '{s}'")),
        }
    }
}
