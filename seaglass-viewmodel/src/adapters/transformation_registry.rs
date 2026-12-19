//! Transformation registry adapter owner.
//!
//! Web shells call this module through `seaglass-web` facades instead of
//! importing transformation backend registries directly.

use crate::ports::transformation_factory::TransformationFactoryPort;
use crate::transformation_shell::{
    create_transformation_with_port, prepare_metadata_lookup, select_metadata,
    TransformationCreateRequest, TransformationShellError,
};
use seaglass_registry_model::TransformationMetadata;
use seaglass_types::pipeline::Transformation;

const OPERATION_AVAILABLE_TRANSFORMATIONS: &str = "available transformations";
const OPERATION_TRANSFORMATION_REGISTRY: &str = "transformation registry";

/// Adapter over the default transformation factory backend.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegistryTransformationFactoryAdapter;

impl TransformationFactoryPort for RegistryTransformationFactoryAdapter {
    type Error = seaglass_transformations::factory::TransformationFactoryError;

    fn create_transformation(
        &self,
        request: TransformationCreateRequest<'_>,
    ) -> Result<Transformation, Self::Error> {
        seaglass_transformations::factory::TransformationFactory::create_transformation(
            request.kind,
            request.column,
            request.params,
            request.separator,
        )
    }
}

/// Create a transformation through the owner adapter boundary.
pub fn create_transformation(
    request: TransformationCreateRequest<'_>,
) -> Result<Transformation, TransformationShellError> {
    create_transformation_with_port(request, &RegistryTransformationFactoryAdapter)
}

/// Get metadata for a transformation by name with platform-specific registry access hidden.
pub fn get_transformation_metadata(
    type_name: &str,
) -> Result<Option<TransformationMetadata>, TransformationShellError> {
    let request = prepare_metadata_lookup(type_name)?;
    let metadata = platform_transformation_metadata(request.type_name())?;
    let Some(metadata) = metadata else {
        return Ok(None);
    };
    let selected = select_metadata(&request, std::slice::from_ref(&metadata))?;
    Ok(Some(selected))
}

/// Get transformation metadata with a unified optional result for UI rendering paths.
pub fn get_transformation_metadata_unified(type_name: &str) -> Option<TransformationMetadata> {
    get_transformation_metadata(type_name).ok().flatten()
}

/// Check if a transformation has registry metadata.
pub fn has_metadata(type_name: &str) -> bool {
    get_transformation_metadata(type_name).is_ok_and(|metadata| metadata.is_some())
}

/// List transformation metadata for contract validation callers.
pub fn list_transformation_metadata_for_contracts(
) -> Result<Vec<TransformationMetadata>, TransformationShellError> {
    platform_list_transformation_metadata()
}

/// Get sorted list of all available transformation names.
pub fn get_available_transformation_names() -> Result<Vec<String>, TransformationShellError> {
    use seaglass_types::parsed::TransformationType;
    #[cfg(not(target_arch = "wasm32"))]
    seaglass_transformations::init::try_init_builtin_transformations().map_err(|error| {
        TransformationShellError::adapter_failure(OPERATION_AVAILABLE_TRANSFORMATIONS, error)
    })?;
    let names = seaglass_transformations::execution::try_get_available_transformation_names()
        .map_err(|error| {
            TransformationShellError::adapter_failure(OPERATION_AVAILABLE_TRANSFORMATIONS, error)
        })?;
    Ok(names
        .into_iter()
        .filter(|name| {
            TransformationType::BUILTINS.iter().any(|kind| {
                kind.as_str() == name && !kind.is_executor_managed() && !kind.is_external()
            })
        })
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
fn platform_transformation_metadata(
    type_name: &str,
) -> Result<Option<TransformationMetadata>, TransformationShellError> {
    seaglass_transformations::init::try_init_builtin_transformations().map_err(|error| {
        TransformationShellError::adapter_failure(OPERATION_TRANSFORMATION_REGISTRY, error)
    })?;
    seaglass_transformations::registry::get_transformation(type_name)
        .map(|metadata| metadata.map(|transformation| transformation.metadata()))
        .map_err(|error| {
            TransformationShellError::adapter_failure(OPERATION_TRANSFORMATION_REGISTRY, error)
        })
}

#[cfg(target_arch = "wasm32")]
fn platform_transformation_metadata(
    type_name: &str,
) -> Result<Option<TransformationMetadata>, TransformationShellError> {
    Ok(
        seaglass_transformations::wasm_registry::TransformationService::shared()
            .get_metadata(type_name),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn platform_list_transformation_metadata(
) -> Result<Vec<TransformationMetadata>, TransformationShellError> {
    seaglass_transformations::init::try_init_builtin_transformations().map_err(|error| {
        TransformationShellError::adapter_failure(OPERATION_TRANSFORMATION_REGISTRY, error)
    })?;
    seaglass_transformations::registry::list_transformations().map_err(|error| {
        TransformationShellError::adapter_failure(OPERATION_TRANSFORMATION_REGISTRY, error)
    })
}

#[cfg(target_arch = "wasm32")]
fn platform_list_transformation_metadata(
) -> Result<Vec<TransformationMetadata>, TransformationShellError> {
    Ok(seaglass_transformations::wasm_registry::TransformationService::shared().list_all())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_KIND: &str = "UpperCase";
    const VALID_COLUMN: &str = "name";
    const EMPTY_KIND: &str = "  ";
    const UNKNOWN_KIND: &str = "NotARealTransformation";
    const PARAMS: &str = "";
    const SEPARATOR: &str = ",";

    fn request(kind: &'static str) -> TransformationCreateRequest<'static> {
        TransformationCreateRequest {
            kind,
            column: VALID_COLUMN,
            params: PARAMS,
            separator: SEPARATOR,
        }
    }

    #[test]
    fn creates_known_transformation_through_owner_adapter() {
        let transformation = create_transformation(request(VALID_KIND))
            .expect("known transformation should be created through owner adapter");

        assert_eq!(transformation.type_name.as_str(), VALID_KIND);
        assert_eq!(transformation.column, VALID_COLUMN);
    }

    #[test]
    fn rejects_empty_kind_before_backend_adapter() {
        let error = create_transformation(request(EMPTY_KIND))
            .expect_err("empty transformation kind should be rejected");

        assert_eq!(error, TransformationShellError::EmptyTransformationKind);
    }

    #[test]
    fn maps_unknown_kind_to_structured_adapter_error() {
        let error = create_transformation(request(UNKNOWN_KIND))
            .expect_err("unknown transformation kind should be mapped");

        assert!(error.to_string().contains("transformation factory"));
        assert!(error.to_string().contains("Unknown transformation type"));
        assert!(error.to_string().contains(UNKNOWN_KIND));
    }
}
