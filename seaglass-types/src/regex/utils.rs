//! Functional core: regex compilation with security limits
//! Shared regex utilities for transformations and validations

use regex::{Regex, RegexBuilder};
use thiserror::Error;

/// Default DFA size limit (10MB) to prevent ReDoS attacks
const DEFAULT_DFA_SIZE_LIMIT: usize = 10_000_000;

/// Default compiled regex size limit (10MB) to prevent ReDoS attacks
const DEFAULT_SIZE_LIMIT: usize = 10_000_000;

#[derive(Debug, Clone, Copy)]
pub struct PatternInput<'a> {
    pub value: &'a str,
    pub pattern: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct PatternReplacementInput<'a> {
    pub value: &'a str,
    pub pattern: &'a str,
    pub replacement: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct PredefinedPatternInput<'a> {
    pub value: &'a str,
    pub pattern_name: &'a str,
}

#[derive(Error, Debug, Clone)]
pub enum RegexError {
    #[error("Invalid regex pattern: {0}")]
    InvalidPattern(String),

    #[error("Pattern compilation failed: {0}")]
    CompilationError(String),

    #[error("Regex pattern too complex (exceeds size limits): {0}")]
    ComplexityLimitExceeded(String),
}

/// Common regex patterns for validation
pub struct RegexPatterns;

impl RegexPatterns {
    /// Email validation pattern (simplified but practical)
    pub const EMAIL: &'static str = r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$";

    /// US phone number pattern (multiple formats)
    pub const US_PHONE: &'static str = r"^(\+1[-.\s]?)?\(?\d{3}\)?[-.\s]?\d{3}[-.\s]?\d{4}$";

    /// International phone pattern (E.164 format)
    pub const INTL_PHONE: &'static str = r"^\+[1-9]\d{1,14}$";

    /// URL pattern
    pub const URL: &'static str = r"^(https?|ftp)://[^\s/$.?#].[^\s]*$";

    /// IPv4 address
    pub const IPV4: &'static str = r"^(?:(?:25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)\.){3}(?:25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)$";

    /// US ZIP code (5 or 9 digits)
    pub const US_ZIP: &'static str = r"^\d{5}(-\d{4})?$";

    /// Credit card number (basic validation)
    pub const CREDIT_CARD: &'static str = r"^\d{13,19}$";

    /// Social Security Number (with or without dashes)
    pub const SSN: &'static str = r"^\d{3}-?\d{2}-?\d{4}$";

    /// Date in ISO format (YYYY-MM-DD)
    pub const ISO_DATE: &'static str = r"^\d{4}-\d{2}-\d{2}$";

    /// Time in 24-hour format (HH:MM or HH:MM:SS)
    pub const TIME_24H: &'static str = r"^([01]?[0-9]|2[0-3]):[0-5][0-9](:[0-5][0-9])?$";

    /// Alphanumeric with underscores (identifier pattern)
    pub const IDENTIFIER: &'static str = r"^[a-zA-Z_][a-zA-Z0-9_]*$";

    /// Hex color code
    pub const HEX_COLOR: &'static str = r"^#[0-9A-Fa-f]{6}$";
}

/// Compiles a user-provided regex pattern with security limits to prevent ReDoS attacks.
///
/// This function uses RegexBuilder to set size limits that prevent malicious patterns
/// from causing CPU exhaustion through catastrophic backtracking or excessive DFA size.
///
/// # Security
/// - Sets DFA size limit to 10MB
/// - Sets compiled regex size limit to 10MB
///
/// # Arguments
/// * `pattern` - The regex pattern to compile (can be user-provided)
///
/// # Returns
/// * `Ok(Regex)` - Successfully compiled regex with security limits
/// * `Err(RegexError)` - Pattern is invalid or exceeds complexity limits
pub fn compile_user_regex(pattern: &str) -> Result<Regex, RegexError> {
    RegexBuilder::new(pattern)
        .size_limit(DEFAULT_SIZE_LIMIT)
        .dfa_size_limit(DEFAULT_DFA_SIZE_LIMIT)
        .build()
        .map_err(|e| {
            // Check if error is due to size limits
            let error_msg = e.to_string();
            if error_msg.contains("size limit") || error_msg.contains("DFA") {
                RegexError::ComplexityLimitExceeded(format!(
                    "Pattern too complex (max size: {}MB): {e}",
                    DEFAULT_SIZE_LIMIT / 1_000_000
                ))
            } else {
                RegexError::CompilationError(error_msg)
            }
        })
}

/// Validates a regex pattern by attempting to compile it with security limits
pub fn validate_pattern(pattern: &str) -> Result<(), RegexError> {
    compile_user_regex(pattern).map(|_| ())
}

/// Compiles and caches a regex pattern with security limits.
///
/// Supports predefined pattern shortcuts (e.g., ":email", ":phone").
/// User-provided patterns are compiled with size limits to prevent ReDoS attacks.
pub fn compile_pattern(pattern: &str) -> Result<Regex, RegexError> {
    // Check if this is a predefined pattern name (e.g., :email, :phone)
    let actual_pattern = if let Some(pattern_name) = pattern.strip_prefix(':') {
        // Remove the colon
        match get_predefined_pattern(pattern_name) {
            Some(predefined) => predefined,
            None => pattern, // Use as-is if not found
        }
    } else {
        pattern
    };

    // AIDEV-NOTE: Predefined patterns are trusted and don't need size limits,
    // but we apply them uniformly for consistency and defense in depth
    compile_user_regex(actual_pattern)
}

/// Tests if a value matches a regex pattern
pub fn matches_pattern(input: PatternInput<'_>) -> Result<bool, RegexError> {
    let regex = compile_pattern(input.pattern)?;
    Ok(regex.is_match(input.value))
}

/// Extracts the first match from a value using a regex pattern
pub fn extract_match(input: PatternInput<'_>) -> Result<Option<String>, RegexError> {
    let regex = compile_pattern(input.pattern)?;
    Ok(regex.find(input.value).map(|m| m.as_str().to_string()))
}

/// Extracts all matches from a value using a regex pattern
pub fn extract_all_matches(input: PatternInput<'_>) -> Result<Vec<String>, RegexError> {
    let regex = compile_pattern(input.pattern)?;
    Ok(regex
        .find_iter(input.value)
        .map(|m| m.as_str().to_string())
        .collect())
}

/// Expands a pattern (if it's a predefined one) and returns the actual regex string
pub fn expand_pattern(pattern: &str) -> String {
    if let Some(pattern_name) = pattern.strip_prefix(':') {
        // Remove the colon
        match get_predefined_pattern(pattern_name) {
            Some(predefined) => predefined.to_string(),
            None => pattern.to_string(), // Use as-is if not found
        }
    } else {
        pattern.to_string()
    }
}

/// Extracts captured groups from a value using a regex pattern
pub fn extract_groups(input: PatternInput<'_>) -> Result<Option<Vec<String>>, RegexError> {
    let regex = compile_pattern(input.pattern)?;
    Ok(regex.captures(input.value).map(|caps| {
        caps.iter()
            .skip(1) // Skip the full match
            .filter_map(|m| m.map(|m| m.as_str().to_string()))
            .collect()
    }))
}

/// Replace all matches in a value using a regex pattern
pub fn replace_all(input: PatternReplacementInput<'_>) -> Result<String, RegexError> {
    let regex = compile_pattern(input.pattern)?;
    Ok(regex
        .replace_all(input.value, input.replacement)
        .to_string())
}

/// Get a predefined pattern by name
pub fn get_predefined_pattern(name: &str) -> Option<&'static str> {
    match name.to_lowercase().as_str() {
        "email" => Some(RegexPatterns::EMAIL),
        "phone" | "us_phone" => Some(RegexPatterns::US_PHONE),
        "intl_phone" | "international_phone" => Some(RegexPatterns::INTL_PHONE),
        "url" | "uri" => Some(RegexPatterns::URL),
        "ipv4" | "ip" => Some(RegexPatterns::IPV4),
        "zip" | "us_zip" | "zipcode" => Some(RegexPatterns::US_ZIP),
        "credit_card" | "creditcard" => Some(RegexPatterns::CREDIT_CARD),
        "ssn" | "social_security" => Some(RegexPatterns::SSN),
        "date" | "iso_date" => Some(RegexPatterns::ISO_DATE),
        "time" | "time_24h" => Some(RegexPatterns::TIME_24H),
        "identifier" | "variable" => Some(RegexPatterns::IDENTIFIER),
        "hex_color" | "color" => Some(RegexPatterns::HEX_COLOR),
        _ => None,
    }
}

/// Validates a value against a predefined pattern
pub fn validate_with_predefined(input: PredefinedPatternInput<'_>) -> Result<bool, RegexError> {
    match get_predefined_pattern(input.pattern_name) {
        Some(pattern) => matches_pattern(PatternInput {
            value: input.value,
            pattern,
        }),
        None => Err(RegexError::InvalidPattern(format!(
            "Unknown predefined pattern: {}",
            input.pattern_name
        ))),
    }
}
