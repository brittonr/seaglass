//! Text and string transformation factory
//!
//! Functional core: pure text transformation creation from parameters.

use super::TransformationFactoryError;
use crate::factory::validation_helpers::{
    parse_comma_separated_list, parse_numeric_param, NumericParam,
};
use crate::factory_owner::{
    build_substring_transformation, SubstringTransformationFactoryRequest,
    TransformationFactoryOwnerError,
};
use seaglass_types::pipeline::Transformation;

const SUBSTRING_PARAM_COUNT: usize = 2;
const SUBSTRING_START_INDEX: usize = 0;
const SUBSTRING_LENGTH_INDEX: usize = 1;
const SUBSTRING_FORMAT_ERROR: &str = "Substring requires start,length format";
const SUBSTRING_OWNER_ERROR_PREFIX: &str = "Substring owner builder failed";

/// Factory for creating text and string transformations
pub struct TextTransformationFactory;

impl TextTransformationFactory {
    /// Create a text or string transformation
    pub fn create_transformation(
        transformation_type: &str,
        column: &str,
        params: &str,
        separator: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        match transformation_type {
            // Basic text transformations (no parameters)
            "Capitalize" => Ok(Transformation::capitalize(column)),
            "UpperCase" => Ok(Transformation::upper_case(column)),
            "LowerCase" => Ok(Transformation::lower_case(column)),
            "Trim" => Ok(Transformation::trim(column)),
            "Length" => Ok(Transformation::length(column)),

            // Advanced string transformations (with parameters)
            "Replace" => Self::create_replace_transformation(column, params, separator),
            "Concatenate" => Self::create_concatenate_transformation(column, params),
            "Substring" => Self::create_substring_transformation(column, params),
            _ => Err(TransformationFactoryError::UnknownType(
                transformation_type.into(),
            )),
        }
    }

    /// Create a replace transformation
    fn create_replace_transformation(
        column: &str,
        params: &str,
        separator: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        let parts: Vec<&str> = params.split(separator).collect();
        if parts.len() != 2 {
            return Err(TransformationFactoryError::InvalidParameters(
                "Replace requires 'from' and 'to' parameters separated by the specified separator"
                    .into(),
            ));
        }
        Ok(Transformation::replace(column, parts[0], parts[1]))
    }

    /// Create a concatenate transformation
    fn create_concatenate_transformation(
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        if params.is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "other column name".into(),
            ));
        }
        // Concatenate expects a vector of column names and optional separator
        let columns = vec![column.into(), params.into()];
        Ok(Transformation::concatenate(columns, None))
    }

    /// Create a substring transformation through the owner adapter path.
    fn create_substring_transformation(
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        let request = parse_substring_request(column, params)?;
        build_substring_transformation(request).map_err(substring_owner_error)
    }

    /// Get list of available text transformations
    pub fn get_available_transformations() -> Vec<&'static str> {
        crate::catalog_owner::available_text_transformations().to_vec()
    }

    /// Get transformation description for UI display
    pub fn get_transformation_description(transformation_type: &str) -> Option<&'static str> {
        crate::catalog_owner::text_transformation_description(transformation_type)
    }
}

fn parse_substring_request<'a>(
    column: &'a str,
    params: &str,
) -> Result<SubstringTransformationFactoryRequest<'a>, TransformationFactoryError> {
    let parts = parse_comma_separated_list(params);
    if parts.len() != SUBSTRING_PARAM_COUNT {
        return Err(TransformationFactoryError::InvalidParameters(
            SUBSTRING_FORMAT_ERROR.into(),
        ));
    }

    let start_index = parse_numeric_param::<u32>(NumericParam {
        parameter_value: &parts[SUBSTRING_START_INDEX],
        parameter_name: "Start index",
    })
    .map_err(|e| TransformationFactoryError::InvalidParameters(e.to_string()))?;
    let max_char_count = parse_numeric_param::<u32>(NumericParam {
        parameter_value: &parts[SUBSTRING_LENGTH_INDEX],
        parameter_name: "Length",
    })
    .map_err(|e| TransformationFactoryError::InvalidParameters(e.to_string()))?;

    Ok(SubstringTransformationFactoryRequest {
        column,
        start: start_index,
        length: Some(max_char_count),
    })
}

fn substring_owner_error(error: TransformationFactoryOwnerError) -> TransformationFactoryError {
    TransformationFactoryError::InvalidParameters(format!(
        "{SUBSTRING_OWNER_ERROR_PREFIX}: {error}"
    ))
}

#[cfg(test)]
mod tests {
    use super::{TextTransformationFactory, TransformationFactoryError};

    const SUBSTRING_TYPE: &str = "Substring";
    const UNKNOWN_TYPE: &str = "UnknownText";
    const TEST_COLUMN: &str = "name";
    const VALID_SUBSTRING_PARAMS: &str = "1,3";
    const ZERO_LENGTH_SUBSTRING_PARAMS: &str = "1,0";
    const BAD_SUBSTRING_FORMAT: &str = "1";
    const COMMA_SEPARATOR: &str = ",";
    const EXPECTED_START: &str = "1";
    const EXPECTED_LENGTH: &str = "3";

    #[test]
    fn substring_factory_builds_intent_backed_transformation() {
        let transformation = TextTransformationFactory::create_transformation(
            SUBSTRING_TYPE,
            TEST_COLUMN,
            VALID_SUBSTRING_PARAMS,
            COMMA_SEPARATOR,
        )
        .expect("valid substring intent should build through text adapter");

        assert_eq!(transformation.type_name.as_str(), SUBSTRING_TYPE);
        assert_eq!(transformation.column, TEST_COLUMN);
        let params = transformation
            .params
            .as_ref()
            .expect("substring adapter should preserve params");
        assert_eq!(
            params.get("start").map(String::as_str),
            Some(EXPECTED_START)
        );
        assert_eq!(
            params.get("length").map(String::as_str),
            Some(EXPECTED_LENGTH)
        );
    }

    #[test]
    fn substring_factory_rejects_bad_param_format() {
        let error = TextTransformationFactory::create_transformation(
            SUBSTRING_TYPE,
            TEST_COLUMN,
            BAD_SUBSTRING_FORMAT,
            COMMA_SEPARATOR,
        )
        .expect_err("bad substring params should fail before adapter construction");

        assert!(matches!(
            error,
            TransformationFactoryError::InvalidParameters(message)
                if message.contains("Substring requires start,length format")
        ));
    }

    #[test]
    fn substring_factory_rejects_invalid_intent_length() {
        let error = TextTransformationFactory::create_transformation(
            SUBSTRING_TYPE,
            TEST_COLUMN,
            ZERO_LENGTH_SUBSTRING_PARAMS,
            COMMA_SEPARATOR,
        )
        .expect_err("invalid substring intent should fail explicitly");

        assert!(matches!(
            error,
            TransformationFactoryError::InvalidParameters(message)
                if message.contains("Substring owner builder failed")
                    && message.contains("length")
        ));
    }

    #[test]
    fn text_factory_reports_unknown_transform_owner() {
        let error = TextTransformationFactory::create_transformation(
            UNKNOWN_TYPE,
            TEST_COLUMN,
            VALID_SUBSTRING_PARAMS,
            COMMA_SEPARATOR,
        )
        .expect_err("unknown text transform should be owned by factory diagnostics");

        assert!(matches!(
            error,
            TransformationFactoryError::UnknownType(transformation_type)
                if transformation_type == UNKNOWN_TYPE
        ));
    }
}
