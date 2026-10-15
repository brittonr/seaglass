//! Transformation registry facade — components call these instead of registry directly.
//!
//! Imperative shell: delegates backend registry work to the viewmodel adapter owner.

use seaglass_registry_model::TransformationMetadata;
use seaglass_types::pipeline::Transformation;
use seaglass_viewmodel::adapters::transformation_registry;
use seaglass_viewmodel::transformation_shell::TransformationShellError;
use tracing::error;

pub use seaglass_viewmodel::transformation_shell::TransformationCreateRequest;

pub type TransformationCreateError = TransformationShellError;

/// Get metadata for a transformation by name.
pub fn get_transformation_metadata(
    type_name: &str,
) -> Result<Option<TransformationMetadata>, TransformationShellError> {
    transformation_registry::get_transformation_metadata(type_name)
}

/// Check if a transformation has registry metadata.
pub fn has_metadata(type_name: &str) -> bool {
    transformation_registry::has_metadata(type_name)
}

/// Get transformation metadata with unified interface.
pub fn get_transformation_metadata_unified(type_name: &str) -> Option<TransformationMetadata> {
    get_transformation_metadata(type_name).ok().flatten()
}

pub fn create_transformation(
    request: TransformationCreateRequest<'_>,
) -> Result<Transformation, TransformationCreateError> {
    transformation_registry::create_transformation(request)
}

pub fn list_transformation_metadata_for_contracts(
) -> Result<Vec<TransformationMetadata>, TransformationShellError> {
    transformation_registry::list_transformation_metadata_for_contracts()
}

/// Get sorted list of all available transformation names.
pub fn get_available_transformation_names() -> Vec<String> {
    match transformation_registry::get_available_transformation_names() {
        Ok(names) => names,
        Err(error) => {
            error!("get_available_transformation_names: registry error: {error}");
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_KIND: &str = "UpperCase";
    const VALID_COLUMN: &str = "name";
    const EMPTY_KIND: &str = "  ";
    const UNKNOWN_KIND: &str = "NotARealTransformation";
    const CREATE_ERROR_EMPTY_KIND: &str = "transformation kind is required";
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
    fn create_transformation_returns_known_transformation() {
        let transformation = create_transformation(request(VALID_KIND))
            .expect("known transformation should be created through service seam");

        assert_eq!(transformation.type_name.as_str(), VALID_KIND);
        assert_eq!(transformation.column, VALID_COLUMN);
    }

    #[test]
    fn create_transformation_rejects_empty_kind_before_factory() {
        let error = create_transformation(request(EMPTY_KIND))
            .expect_err("empty transformation kind should be rejected");

        assert!(error.to_string().contains(CREATE_ERROR_EMPTY_KIND));
    }

    #[test]
    fn create_transformation_maps_unknown_kind_error() {
        let error = create_transformation(request(UNKNOWN_KIND))
            .expect_err("unknown transformation kind should be mapped");

        assert!(error.to_string().contains("transformation factory"));
        assert!(error.to_string().contains("Unknown transformation type"));
        assert!(error.to_string().contains(UNKNOWN_KIND));
    }
}
