//! Pure transformation contracts and intents.
//!
//! These types describe durable transformation decisions without owning
//! executable construction, parameter execution, or DataFrame validation.

use std::collections::HashMap;
use thiserror::Error;

const SUBSTRING_TYPE_NAME: &str = "Substring";
const SUBSTRING_START_PARAM: &str = "start";
const SUBSTRING_LENGTH_PARAM: &str = "length";
const SUBSTRING_PARAM_CAPACITY: usize = 2;
const MIN_SUBSTRING_LENGTH: u32 = 1;

/// Errors emitted by checked transformation contract constructors.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TransformationContractError {
    /// A column-owned intent was built without a source column.
    #[error("substring intent contract rejected empty column")]
    EmptyColumn,

    /// A substring intent requested an invalid result length.
    #[error("substring intent contract rejected invalid length")]
    InvalidLength,
}

/// Durable intent for a substring transformation.
///
/// This is the shared contract boundary: owner adapters turn this intent into
/// executable `Transformation` values, while compatibility wrappers may still
/// expose the historical constructor path during migration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubstringTransformIntent {
    column: String,
    start: u32,
    length: Option<u32>,
}

impl SubstringTransformIntent {
    /// Build a checked substring intent for owner adapters.
    pub fn new(
        column: impl Into<String>,
        start: u32,
        length: Option<u32>,
    ) -> Result<Self, TransformationContractError> {
        let intent = Self {
            column: column.into(),
            start,
            length,
        };
        validate_substring_intent(&intent)?;
        Ok(intent)
    }

    /// Build the historical compatibility intent without changing legacy
    /// constructor behavior.
    pub fn from_compatible_parts(
        column: impl Into<String>,
        start: u32,
        length: Option<u32>,
    ) -> Self {
        let column = column.into();
        debug_assert!(!column.is_empty(), "column name cannot be empty");
        debug_assert!(
            !matches!(length, Some(value) if value < MIN_SUBSTRING_LENGTH),
            "length must be > 0 when specified, got 0"
        );

        Self {
            column,
            start,
            length,
        }
    }

    /// Transformation kind described by this intent.
    pub fn type_name(&self) -> &'static str {
        SUBSTRING_TYPE_NAME
    }

    /// Source column described by this intent.
    pub fn column(&self) -> &str {
        &self.column
    }

    /// Zero-based start offset described by this intent.
    pub fn start(&self) -> u32 {
        self.start
    }

    /// Optional max character count described by this intent.
    pub fn length(&self) -> Option<u32> {
        self.length
    }

    /// Compatibility parameter payload expected by legacy transformation values.
    pub fn params(&self) -> HashMap<String, String> {
        let mut params = HashMap::with_capacity(SUBSTRING_PARAM_CAPACITY);
        params.insert(SUBSTRING_START_PARAM.to_string(), self.start.to_string());
        if let Some(length) = self.length {
            params.insert(SUBSTRING_LENGTH_PARAM.to_string(), length.to_string());
        }
        params
    }

    /// Human-readable description preserved for compatibility constructors.
    pub fn description(&self) -> String {
        if let Some(length) = self.length {
            format!(
                "Substring of '{}' from {} for {} characters",
                self.column, self.start, length
            )
        } else {
            format!("Substring of '{}' from {} to end", self.column, self.start)
        }
    }
}

const fn validate_substring_intent(
    intent: &SubstringTransformIntent,
) -> Result<(), TransformationContractError> {
    if intent.column.is_empty() {
        return Err(TransformationContractError::EmptyColumn);
    }

    if matches!(intent.length, Some(length) if length < MIN_SUBSTRING_LENGTH) {
        return Err(TransformationContractError::InvalidLength);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{SubstringTransformIntent, TransformationContractError};

    const TEST_COLUMN: &str = "name";
    const EMPTY_COLUMN: &str = "";
    const START_OFFSET: u32 = 1;
    const VALID_LENGTH: u32 = 3;
    const INVALID_LENGTH: u32 = 0;

    #[test]
    fn substring_intent_exposes_contract_fields() {
        let intent = SubstringTransformIntent::new(TEST_COLUMN, START_OFFSET, Some(VALID_LENGTH))
            .expect("valid substring intent should build");

        assert_eq!(intent.type_name(), "Substring");
        assert_eq!(intent.column(), TEST_COLUMN);
        assert_eq!(intent.start(), START_OFFSET);
        assert_eq!(intent.length(), Some(VALID_LENGTH));
        assert_eq!(
            intent.description(),
            "Substring of 'name' from 1 for 3 characters"
        );

        let params = intent.params();
        assert_eq!(params.get("start").map(String::as_str), Some("1"));
        assert_eq!(params.get("length").map(String::as_str), Some("3"));
    }

    #[test]
    fn substring_intent_rejects_empty_column() {
        let error = SubstringTransformIntent::new(EMPTY_COLUMN, START_OFFSET, Some(VALID_LENGTH))
            .expect_err("empty column should be rejected by checked intent");

        assert_eq!(error, TransformationContractError::EmptyColumn);
    }

    #[test]
    fn substring_intent_rejects_zero_length() {
        let error = SubstringTransformIntent::new(TEST_COLUMN, START_OFFSET, Some(INVALID_LENGTH))
            .expect_err("zero length should be rejected by checked intent");

        assert_eq!(error, TransformationContractError::InvalidLength);
    }
}
