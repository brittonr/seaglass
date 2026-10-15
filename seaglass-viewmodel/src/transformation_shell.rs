//! Pure transformation request contracts for web shells.
//!
//! Dioxus signals, browser APIs, Nickel validation, timestamps, and IDs stay in
//! `seaglass-web`. Backend registry calls stay behind adapter ports. This module
//! only validates and shapes plain transformation facts.

pub use crate::ports::transformation_factory::TransformationFactoryPort;
use seaglass_registry_model::TransformationMetadata;
use seaglass_types::pipeline::Transformation;
use serde_json::Value;

const ERROR_EMPTY_KIND: &str = "transformation kind is required";
const ERROR_NUL_KIND: &str = "transformation kind must not contain NUL";
const ERROR_INVALID_PIPELINE_JSON: &str = "pipeline import validation expects a JSON object";
const OPERATION_TRANSFORMATION_FACTORY: &str = "transformation factory";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataLookupRequest {
    type_name: String,
}

impl MetadataLookupRequest {
    pub fn type_name(&self) -> &str {
        &self.type_name
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransformationCreateRequest<'a> {
    pub kind: &'a str,
    pub column: &'a str,
    pub params: &'a str,
    pub separator: &'a str,
}

#[derive(Debug, Clone)]
pub struct ImportValidationRequest {
    pub pipeline_json: Value,
    pub metadata: Vec<TransformationMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransformationShellError {
    #[error("{ERROR_EMPTY_KIND}")]
    EmptyTransformationKind,

    #[error("{ERROR_NUL_KIND}")]
    NulTransformationKind,

    #[error("No metadata available for {type_name}")]
    MissingMetadata { type_name: String },

    #[error("{ERROR_INVALID_PIPELINE_JSON}")]
    InvalidPipelineJson,

    #[error("{operation} adapter failed: {message}")]
    AdapterFailure { operation: String, message: String },

    #[error("contract validation failed: {message}")]
    ContractValidationFailed { message: String },
}

impl TransformationShellError {
    pub fn adapter_failure(operation: impl Into<String>, error: impl std::fmt::Display) -> Self {
        Self::AdapterFailure {
            operation: operation.into(),
            message: error.to_string(),
        }
    }

    pub fn contract_validation_failed(error: impl std::fmt::Display) -> Self {
        Self::ContractValidationFailed {
            message: error.to_string(),
        }
    }
}

pub fn prepare_metadata_lookup(
    type_name: impl Into<String>,
) -> Result<MetadataLookupRequest, TransformationShellError> {
    let type_name = type_name.into();
    validate_transformation_kind(&type_name)?;
    Ok(MetadataLookupRequest { type_name })
}

pub fn select_metadata(
    request: &MetadataLookupRequest,
    catalog: &[TransformationMetadata],
) -> Result<TransformationMetadata, TransformationShellError> {
    validate_transformation_kind(request.type_name())?;
    catalog
        .iter()
        .find(|metadata| metadata.name == request.type_name())
        .cloned()
        .ok_or_else(|| TransformationShellError::MissingMetadata {
            type_name: request.type_name.clone(),
        })
}

pub fn prepare_create_request(
    request: TransformationCreateRequest<'_>,
) -> Result<TransformationCreateRequest<'_>, TransformationShellError> {
    validate_transformation_kind(request.kind)?;
    Ok(request)
}

pub fn create_transformation_with_port<P>(
    request: TransformationCreateRequest<'_>,
    port: &P,
) -> Result<Transformation, TransformationShellError>
where
    P: TransformationFactoryPort + ?Sized,
{
    let request = prepare_create_request(request)?;
    port.create_transformation(request).map_err(|error| {
        TransformationShellError::adapter_failure(OPERATION_TRANSFORMATION_FACTORY, error)
    })
}

pub fn prepare_import_validation(
    pipeline_json: Value,
    metadata: Vec<TransformationMetadata>,
) -> Result<ImportValidationRequest, TransformationShellError> {
    if !pipeline_json.is_object() {
        return Err(TransformationShellError::InvalidPipelineJson);
    }
    Ok(ImportValidationRequest {
        pipeline_json,
        metadata,
    })
}

pub fn contract_validation_warnings<E>(
    validation_result: Result<Vec<String>, E>,
) -> Result<Vec<String>, TransformationShellError>
where
    E: std::fmt::Display,
{
    validation_result.map_err(TransformationShellError::contract_validation_failed)
}

fn validate_transformation_kind(kind: &str) -> Result<(), TransformationShellError> {
    if kind.trim().is_empty() {
        return Err(TransformationShellError::EmptyTransformationKind);
    }
    if kind.contains('\0') {
        return Err(TransformationShellError::NulTransformationKind);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const VALID_KIND: &str = "UpperCase";
    const UNKNOWN_KIND: &str = "Missing";
    const VALID_COLUMN: &str = "name";
    const VALID_PARAMS: &str = "{}";
    const VALID_SEPARATOR: &str = ",";
    const FACTORY_FAILURE: &str = "factory offline";
    const FIRST_DESCRIPTION: &str = "first matching entry";
    const LATER_DESCRIPTION: &str = "later matching entry";
    const ZERO_CALLS: u32 = 0;
    const ONE_CALL: u32 = 1;

    struct RecordingFactoryPort {
        calls: Cell<u32>,
        result: Result<Transformation, &'static str>,
    }

    impl TransformationFactoryPort for RecordingFactoryPort {
        type Error = &'static str;

        fn create_transformation(
            &self,
            _request: TransformationCreateRequest<'_>,
        ) -> Result<Transformation, Self::Error> {
            self.calls.set(self.calls.get() + ONE_CALL);
            self.result.clone()
        }
    }

    fn metadata(name: &str) -> TransformationMetadata {
        TransformationMetadata::new(name, Vec::new())
    }

    fn transformation(name: &str) -> Transformation {
        Transformation::new(name, VALID_COLUMN, "test transformation")
    }

    fn successful_factory_port() -> RecordingFactoryPort {
        RecordingFactoryPort {
            calls: Cell::new(ZERO_CALLS),
            result: Ok(transformation(VALID_KIND)),
        }
    }

    fn failing_factory_port() -> RecordingFactoryPort {
        RecordingFactoryPort {
            calls: Cell::new(ZERO_CALLS),
            result: Err(FACTORY_FAILURE),
        }
    }

    fn valid_create_request() -> TransformationCreateRequest<'static> {
        TransformationCreateRequest {
            kind: VALID_KIND,
            column: VALID_COLUMN,
            params: VALID_PARAMS,
            separator: VALID_SEPARATOR,
        }
    }

    #[test]
    fn selects_first_matching_metadata_for_valid_lookup() {
        let request = prepare_metadata_lookup(VALID_KIND).expect("lookup request is valid");
        let mut first_match = metadata(VALID_KIND);
        first_match.description = FIRST_DESCRIPTION.to_string();
        let mut later_match = metadata(VALID_KIND);
        later_match.description = LATER_DESCRIPTION.to_string();
        let catalog = vec![metadata("LowerCase"), first_match, later_match];

        let selected = select_metadata(&request, &catalog).expect("metadata exists");

        assert_eq!(selected.name, VALID_KIND);
        assert_eq!(selected.description, FIRST_DESCRIPTION);
    }

    #[test]
    fn prepares_valid_create_request() {
        let request = prepare_create_request(valid_create_request()).expect("request is valid");

        assert_eq!(request.kind, VALID_KIND);
        assert_eq!(request.column, VALID_COLUMN);
        assert_eq!(request.params, VALID_PARAMS);
        assert_eq!(request.separator, VALID_SEPARATOR);
    }

    #[test]
    fn creates_transformation_with_valid_port_request() {
        let port = successful_factory_port();

        let transformation = create_transformation_with_port(valid_create_request(), &port)
            .expect("valid request should call the factory port");

        assert_eq!(transformation.type_name.as_str(), VALID_KIND);
        assert_eq!(port.calls.get(), ONE_CALL);
    }

    #[test]
    fn rejects_invalid_create_request_before_factory_port() {
        let port = successful_factory_port();
        let invalid_request = TransformationCreateRequest {
            kind: "  ",
            ..valid_create_request()
        };

        let error = create_transformation_with_port(invalid_request, &port)
            .expect_err("invalid request should not call the factory port");

        assert_eq!(error, TransformationShellError::EmptyTransformationKind);
        assert_eq!(port.calls.get(), ZERO_CALLS);
    }

    #[test]
    fn maps_factory_port_failure() {
        let port = failing_factory_port();

        let error = create_transformation_with_port(valid_create_request(), &port)
            .expect_err("factory port failure should be structured");

        assert_eq!(port.calls.get(), ONE_CALL);
        assert_eq!(
            error,
            TransformationShellError::AdapterFailure {
                operation: OPERATION_TRANSFORMATION_FACTORY.to_string(),
                message: FACTORY_FAILURE.to_string(),
            }
        );
    }

    #[test]
    fn prepares_import_validation_request_from_plain_facts() {
        let pipeline_json = serde_json::json!({ "nodes": [] });
        let metadata = vec![metadata(VALID_KIND)];

        let request = prepare_import_validation(pipeline_json.clone(), metadata.clone())
            .expect("pipeline JSON object is valid");

        assert_eq!(request.pipeline_json, pipeline_json);
        assert_eq!(request.metadata.len(), metadata.len());
    }

    #[test]
    fn rejects_missing_metadata_without_panic() {
        let request = prepare_metadata_lookup(UNKNOWN_KIND).expect("lookup request is valid");

        let error = select_metadata(&request, &[]).expect_err("metadata is absent");

        assert_eq!(
            error,
            TransformationShellError::MissingMetadata {
                type_name: UNKNOWN_KIND.to_string()
            }
        );
    }

    #[test]
    fn rejects_invalid_metadata_lookup_names() {
        let empty_error = prepare_metadata_lookup("").expect_err("empty kind is invalid");
        let whitespace_error =
            prepare_metadata_lookup("  ").expect_err("whitespace-only kind is invalid");
        let nul_error = prepare_metadata_lookup("Bad\0Kind").expect_err("NUL kind is invalid");

        assert_eq!(
            empty_error,
            TransformationShellError::EmptyTransformationKind
        );
        assert_eq!(
            whitespace_error,
            TransformationShellError::EmptyTransformationKind
        );
        assert_eq!(nul_error, TransformationShellError::NulTransformationKind);
    }

    #[test]
    fn rejects_non_object_import_validation_payload() {
        let error = prepare_import_validation(serde_json::json!([]), Vec::new())
            .expect_err("pipeline JSON must be an object");

        assert_eq!(error, TransformationShellError::InvalidPipelineJson);
    }

    #[test]
    fn maps_contract_validation_failure() {
        let error = contract_validation_warnings::<&str>(Err("bad contract"))
            .expect_err("contract validation failure maps to shell error");

        assert_eq!(
            error,
            TransformationShellError::ContractValidationFailed {
                message: "bad contract".to_string()
            }
        );
    }

    #[test]
    fn maps_adapter_failure() {
        let error = TransformationShellError::adapter_failure("registry", "offline");

        assert_eq!(
            error,
            TransformationShellError::AdapterFailure {
                operation: "registry".to_string(),
                message: "offline".to_string()
            }
        );
    }
}
