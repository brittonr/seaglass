//! Canonical owner builders for selected transformation factory families.
//!
//! These builders own checked construction semantics for migrated factory
//! slices. Durable model compatibility constructors may remain elsewhere, but
//! new transformation-domain callers should use these owner entry points.

use seaglass_types::pipeline::Transformation;
use seaglass_types::transformation_contracts::{
    SubstringTransformIntent, TransformationContractError,
};

const SUBSTRING_COLUMN_FACT: &str = "column";
const SUBSTRING_LENGTH_FACT: &str = "length";

/// Checked request for constructing a substring transformation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubstringTransformationFactoryRequest<'a> {
    pub column: &'a str,
    pub start: u32,
    pub length: Option<u32>,
}

/// Errors from canonical factory-owner builders.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransformationFactoryOwnerError {
    /// A selected-family builder received an invalid fact.
    #[error("invalid substring factory fact `{fact}`: {reason}")]
    InvalidSubstringFact { fact: &'static str, reason: String },
}

/// Build a checked substring transformation through the owner boundary.
pub fn build_substring_transformation(
    request: SubstringTransformationFactoryRequest<'_>,
) -> Result<Transformation, TransformationFactoryOwnerError> {
    let intent = SubstringTransformIntent::new(request.column, request.start, request.length)
        .map_err(substring_contract_error)?;
    Ok(substring_transformation_from_intent(&intent))
}

fn substring_transformation_from_intent(intent: &SubstringTransformIntent) -> Transformation {
    let description = intent.description();
    Transformation::new(intent.type_name(), intent.column(), &description)
        .with_params(intent.params())
}

fn substring_contract_error(error: TransformationContractError) -> TransformationFactoryOwnerError {
    let fact = substring_error_fact(&error);
    TransformationFactoryOwnerError::InvalidSubstringFact {
        fact,
        reason: error.to_string(),
    }
}

fn substring_error_fact(error: &TransformationContractError) -> &'static str {
    match error {
        TransformationContractError::EmptyColumn => SUBSTRING_COLUMN_FACT,
        TransformationContractError::InvalidLength => SUBSTRING_LENGTH_FACT,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        build_substring_transformation, SubstringTransformationFactoryRequest,
        TransformationFactoryOwnerError,
    };
    use seaglass_types::pipeline::Transformation;

    const TEST_COLUMN: &str = "name";
    const EMPTY_COLUMN: &str = "";
    const START_OFFSET: u32 = 1;
    const VALID_LENGTH: u32 = 3;
    const INVALID_LENGTH: u32 = 0;
    const SUBSTRING_TYPE: &str = "Substring";
    const SUBSTRING_DESCRIPTION: &str = "Substring of 'name' from 1 for 3 characters";
    const SUBSTRING_TO_END_DESCRIPTION: &str = "Substring of 'name' from 1 to end";
    const START_PARAM: &str = "start";
    const LENGTH_PARAM: &str = "length";
    const START_TEXT: &str = "1";
    const LENGTH_TEXT: &str = "3";

    #[test]
    fn substring_owner_builder_builds_expected_transformation() {
        let transformation = build_substring_transformation(valid_request(Some(VALID_LENGTH)))
            .expect("valid owner request should build");

        assert_eq!(transformation.type_name.as_str(), SUBSTRING_TYPE);
        assert_eq!(transformation.column, TEST_COLUMN);
        assert_eq!(transformation.description, SUBSTRING_DESCRIPTION);
        let params = transformation.params.as_ref().expect("substring params");
        assert_eq!(
            params.get(START_PARAM).map(String::as_str),
            Some(START_TEXT)
        );
        assert_eq!(
            params.get(LENGTH_PARAM).map(String::as_str),
            Some(LENGTH_TEXT)
        );
    }

    #[test]
    fn substring_owner_builder_matches_legacy_constructor() {
        let owner = build_substring_transformation(valid_request(Some(VALID_LENGTH)))
            .expect("valid owner request should build");
        let legacy = Transformation::substring(TEST_COLUMN, START_OFFSET, Some(VALID_LENGTH));

        assert_eq!(owner.type_name, legacy.type_name);
        assert_eq!(owner.column, legacy.column);
        assert_eq!(owner.description, legacy.description);
        assert_eq!(owner.params, legacy.params);
    }

    #[test]
    fn substring_owner_builder_matches_legacy_constructor_without_length() {
        let owner = build_substring_transformation(valid_request(None))
            .expect("valid owner request should build without length");
        let legacy = Transformation::substring(TEST_COLUMN, START_OFFSET, None);

        assert_eq!(owner.type_name, legacy.type_name);
        assert_eq!(owner.column, legacy.column);
        assert_eq!(owner.description, SUBSTRING_TO_END_DESCRIPTION);
        assert_eq!(owner.description, legacy.description);
        assert_eq!(owner.params, legacy.params);
    }

    #[test]
    fn substring_owner_builder_rejects_empty_column() {
        let error = build_substring_transformation(SubstringTransformationFactoryRequest {
            column: EMPTY_COLUMN,
            start: START_OFFSET,
            length: Some(VALID_LENGTH),
        })
        .expect_err("empty column should fail at owner boundary");

        assert_eq!(invalid_fact(error), "column");
    }

    #[test]
    fn substring_owner_builder_rejects_zero_length() {
        let error = build_substring_transformation(valid_request(Some(INVALID_LENGTH)))
            .expect_err("zero length should fail at owner boundary");

        assert_eq!(invalid_fact(error), "length");
    }

    fn valid_request(length: Option<u32>) -> SubstringTransformationFactoryRequest<'static> {
        SubstringTransformationFactoryRequest {
            column: TEST_COLUMN,
            start: START_OFFSET,
            length,
        }
    }

    fn invalid_fact(error: TransformationFactoryOwnerError) -> &'static str {
        match error {
            TransformationFactoryOwnerError::InvalidSubstringFact { fact, reason } => {
                assert!(!reason.is_empty());
                fact
            }
        }
    }
}
