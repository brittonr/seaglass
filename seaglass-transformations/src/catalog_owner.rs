//! Built-in transformation catalog owner seams.
//!
//! Registry-facing factories can consume these request/result cores without
//! owning transformation-family metadata directly.

use crate::factory::{TextTransformationFactory, TransformationFactoryError};
use seaglass_types::pipeline::Transformation;

const TEXT_TRANSFORMATION_IDS: &[&str] = &[
    "Capitalize",
    "UpperCase",
    "LowerCase",
    "Trim",
    "Length",
    "Replace",
    "Concatenate",
    "Substring",
];

/// Metadata-only text transformation catalog entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextTransformationCatalogMetadata {
    pub transformation_type: String,
    pub description: &'static str,
}

/// Catalog metadata failures that do not require execution-pack setup.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CatalogMetadataError {
    #[error("unknown text transformation metadata: {0}")]
    UnknownTextTransformation(String),
}

/// Explicit request for constructing a text-family transformation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextTransformationCatalogRequest<'a> {
    pub transformation_type: &'a str,
    pub column: &'a str,
    pub params: &'a str,
    pub separator: &'a str,
}

/// Text-family transformation IDs in stable catalog order.
pub fn available_text_transformations() -> &'static [&'static str] {
    TEXT_TRANSFORMATION_IDS
}

/// Text-family transformation description metadata.
pub fn text_transformation_description(transformation_type: &str) -> Option<&'static str> {
    match transformation_type {
        "Capitalize" => Some("Convert text to uppercase"),
        "UpperCase" => Some("Convert text to uppercase"),
        "LowerCase" => Some("Convert text to lowercase"),
        "Trim" => Some("Remove leading and trailing whitespace"),
        "Length" => Some("Calculate the length of text"),
        "Replace" => Some("Replace all occurrences of text with another"),
        "Concatenate" => Some("Join text from multiple columns"),
        "Substring" => Some("Extract a portion of text"),
        _ => None,
    }
}

/// Return metadata-only text catalog facts without constructing transformations.
pub fn text_transformation_metadata(
    transformation_type: &str,
) -> Result<TextTransformationCatalogMetadata, CatalogMetadataError> {
    let description = text_transformation_description(transformation_type).ok_or_else(|| {
        CatalogMetadataError::UnknownTextTransformation(transformation_type.to_string())
    })?;
    Ok(TextTransformationCatalogMetadata {
        transformation_type: transformation_type.to_string(),
        description,
    })
}

/// Construct a text-family transformation from explicit catalog facts.
pub fn create_text_transformation(
    request: TextTransformationCatalogRequest<'_>,
) -> Result<Transformation, TransformationFactoryError> {
    TextTransformationFactory::create_transformation(
        request.transformation_type,
        request.column,
        request.params,
        request.separator,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const UPPER_CASE_TYPE: &str = "UpperCase";
    const SUBSTRING_TYPE: &str = "Substring";
    const UNKNOWN_TYPE: &str = "UnknownText";
    const TEST_COLUMN: &str = "name";
    const EMPTY_PARAMS: &str = "";
    const BAD_SUBSTRING_PARAMS: &str = "start";
    const COMMA_SEPARATOR: &str = ",";

    #[test]
    fn text_catalog_metadata_returns_catalog_only_facts() {
        let metadata = text_transformation_metadata(UPPER_CASE_TYPE)
            .expect("known text metadata should be available");

        assert_eq!(metadata.transformation_type, UPPER_CASE_TYPE);
        assert_eq!(metadata.description, "Convert text to uppercase");
    }

    #[test]
    fn text_catalog_metadata_rejects_unknown_type_structurally() {
        let error = text_transformation_metadata(UNKNOWN_TYPE)
            .expect_err("unknown text metadata should fail without factory setup");

        assert_eq!(
            error,
            CatalogMetadataError::UnknownTextTransformation(UNKNOWN_TYPE.to_string())
        );
    }

    #[test]
    fn text_catalog_owner_creates_valid_transformation() {
        let transformation = create_text_transformation(TextTransformationCatalogRequest {
            transformation_type: UPPER_CASE_TYPE,
            column: TEST_COLUMN,
            params: EMPTY_PARAMS,
            separator: COMMA_SEPARATOR,
        })
        .expect("valid text transformation should be created");

        assert_eq!(transformation.type_name.as_str(), UPPER_CASE_TYPE);
        assert_eq!(transformation.column, TEST_COLUMN);
        assert!(available_text_transformations().contains(&UPPER_CASE_TYPE));
        assert_eq!(
            text_transformation_description(UPPER_CASE_TYPE),
            Some("Convert text to uppercase")
        );
    }

    #[test]
    fn text_catalog_owner_rejects_malformed_arguments() {
        let error = create_text_transformation(TextTransformationCatalogRequest {
            transformation_type: SUBSTRING_TYPE,
            column: TEST_COLUMN,
            params: BAD_SUBSTRING_PARAMS,
            separator: COMMA_SEPARATOR,
        })
        .expect_err("substring requires start and length");

        assert!(matches!(
            error,
            TransformationFactoryError::InvalidParameters(message)
                if message.contains("Substring requires start,length format")
        ));
    }

    #[test]
    fn text_catalog_owner_rejects_unknown_metadata() {
        let error = create_text_transformation(TextTransformationCatalogRequest {
            transformation_type: UNKNOWN_TYPE,
            column: TEST_COLUMN,
            params: EMPTY_PARAMS,
            separator: COMMA_SEPARATOR,
        })
        .expect_err("unknown text metadata should fail closed");

        assert!(matches!(
            error,
            TransformationFactoryError::UnknownType(transformation_type)
                if transformation_type == UNKNOWN_TYPE
        ));
        assert_eq!(text_transformation_description(UNKNOWN_TYPE), None);
    }
}
