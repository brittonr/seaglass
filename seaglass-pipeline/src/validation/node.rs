//! Node-level validation functions.

use super::condition::validate_condition;
use super::error::PipelineValidationError;
use crate::schema::{Node, Transformation};
use crate::transformation_semantics::{BuiltinTransformationSemantics, TransformationSemantics};
use crate::InputSource;
use regex::Regex;
use seaglass_registry_model::metadata::{
    errors::RegistryError, transform::TransformationMetadata,
};
use std::collections::HashSet;

/// Validates pipeline nodes
pub fn validate_nodes(nodes: &[Node]) -> Result<(), PipelineValidationError> {
    ensure_node_metadata(nodes)?;
    debug_assert!(nodes.iter().all(|node| !node.id.trim().is_empty()));
    debug_assert!(nodes.iter().all(|node| !node.name.trim().is_empty()));
    // Check for duplicate node IDs
    let mut node_ids = HashSet::new();
    for node in nodes {
        if !node_ids.insert(&node.id) {
            return Err(PipelineValidationError::DuplicateNodeId(node.id.clone()));
        }

        // Validate node input sources
        match &node.input_source {
            InputSource::Original | InputSource::File => {
                // These are always valid
            }
            InputSource::Node(referenced_id) | InputSource::NodeUnmatched(referenced_id) => {
                // Check if the referenced node exists in the pipeline
                if !nodes.iter().any(|n| &n.id == referenced_id) {
                    return Err(PipelineValidationError::InputNodeNotFound(
                        referenced_id.clone(),
                    ));
                }
            }
        }

        // Validate node validations if present
        for validation in &node.validations {
            if validation.enabled {
                if let Some(expr) = &validation.expression {
                    validate_condition(expr)?;
                }
            }
        }
    }

    Ok(())
}

fn ensure_node_metadata(nodes: &[Node]) -> Result<(), PipelineValidationError> {
    for node in nodes {
        if node.id.trim().is_empty() {
            return Err(PipelineValidationError::MissingField(
                "Node id must not be empty".to_string(),
            ));
        }
        if node.name.trim().is_empty() {
            return Err(PipelineValidationError::MissingField(format!(
                "Node '{}' name must not be empty",
                node.id
            )));
        }
    }

    Ok(())
}

fn ensure_validation_registry_initialized() -> Result<(), PipelineValidationError> {
    seaglass_transformations::init::try_init_builtin_transformations()
        .map(|_| ())
        .map_err(|error| {
            PipelineValidationError::ValidationPrerequisite(format!(
                "failed to register transformations for validation: {error}"
            ))
        })
}

fn collect_valid_transformation_names(
    listed: Result<Vec<TransformationMetadata>, RegistryError>,
) -> Result<HashSet<String>, PipelineValidationError> {
    listed
        .map(|transformations| {
            transformations
                .into_iter()
                .map(|transformation| transformation.name)
                .collect::<HashSet<String>>()
        })
        .map_err(|error| {
            PipelineValidationError::ValidationPrerequisite(format!(
                "failed to list registered transformations: {error}"
            ))
        })
}

/// Validates transformations in all nodes using built-in semantics.
pub fn validate_transformations(nodes: &[Node]) -> Result<(), PipelineValidationError> {
    validate_transformations_with_semantics(nodes, &BuiltinTransformationSemantics::new())
}

/// Validates transformations in all nodes using an explicit semantics provider.
pub fn validate_transformations_with_semantics<S>(
    nodes: &[Node],
    semantics: &S,
) -> Result<(), PipelineValidationError>
where
    S: TransformationSemantics,
{
    ensure_node_metadata(nodes)?;
    debug_assert!(nodes.iter().all(|node| !node.id.trim().is_empty()));
    debug_assert!(nodes.iter().all(|node| !node.name.trim().is_empty()));
    ensure_validation_registry_initialized()?;
    let valid_transformation_names = collect_valid_transformation_names(
        seaglass_transformations::registry::list_transformations(),
    )?;

    for node in nodes {
        for transformation in &node.transformations {
            // Check transformation type unless executor-managed special-case code
            // owns the transform outside the shared registry.
            if !transformation.type_name.is_executor_managed()
                && !valid_transformation_names.contains(transformation.type_name.as_str())
            {
                // Create helpful error message with available transformations
                let mut available_names: Vec<String> =
                    valid_transformation_names.iter().cloned().collect();
                available_names.sort();

                return Err(PipelineValidationError::InvalidTransformationType(format!(
                    "Unknown transformation type '{}'\nAvailable transformations: {}\nUse 'cli list-transformations' to see all available transformations with descriptions.",
                    transformation.type_name,
                    available_names.join(", ")
                )));
            }

            // Validate required parameters based on type
            validate_transformation_params_with_semantics(transformation, semantics)?;

            // Validate transformation output validation if present
            if let Some(validation) = &transformation.validate {
                if let Some(pattern) = &validation.pattern {
                    if let Err(e) = Regex::new(pattern) {
                        return Err(PipelineValidationError::InvalidPattern(format!(
                            "Invalid regex pattern for transformation validation: {e}"
                        )));
                    }
                }
            }
        }
    }

    Ok(())
}

fn transformation_column_shape_is_valid(transformation: &Transformation) -> bool {
    transformation.type_name.is_data_operation()
        || transformation.column == "*"
        || !transformation.column.trim().is_empty()
}

fn require_transformation_semantics<S>(
    transformation: &Transformation,
    semantics: &S,
) -> Result<(), PipelineValidationError>
where
    S: TransformationSemantics,
{
    semantics
        .require_entry(&transformation.type_name)
        .map_err(|error| PipelineValidationError::ValidationPrerequisite(error.to_string()))
}

/// Validates transformation-specific parameters using built-in semantics.
#[cfg(test)]
fn validate_transformation_params(
    transformation: &Transformation,
) -> Result<(), PipelineValidationError> {
    validate_transformation_params_with_semantics(
        transformation,
        &BuiltinTransformationSemantics::new(),
    )
}

/// Validates transformation-specific parameters using an explicit semantics provider.
fn validate_transformation_params_with_semantics<S>(
    transformation: &Transformation,
    semantics: &S,
) -> Result<(), PipelineValidationError>
where
    S: TransformationSemantics,
{
    debug_assert!(!transformation.type_name.as_str().is_empty());
    if !transformation_column_shape_is_valid(transformation) {
        return Err(PipelineValidationError::ColumnValidation(format!(
            "Transformation '{}' requires a non-empty column",
            transformation.type_name
        )));
    }

    require_transformation_semantics(transformation, semantics)?;

    let required_params = semantics.required_params(&transformation.type_name);
    if required_params.is_empty() {
        return Ok(());
    }

    let params = transformation.params.as_ref().ok_or_else(|| {
        PipelineValidationError::MissingField(format!(
            "Missing parameters for {} transformation on column {}",
            transformation.type_name, transformation.column
        ))
    })?;

    for required_param in required_params {
        if !params.contains_key(*required_param) {
            return Err(PipelineValidationError::MissingField(format!(
                "{} transformation on column {} requires '{}' parameter",
                transformation.type_name, transformation.column, required_param
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_node_id_fails_closed_in_release_validation() {
        let node = Node::new(" ", "Node 1");

        let error = validate_nodes(&[node]).expect_err("empty node id should fail validation");

        assert!(matches!(error, PipelineValidationError::MissingField(_)));
        assert!(error.to_string().contains("Node id must not be empty"));
    }

    #[test]
    fn empty_node_name_fails_closed_in_release_validation() {
        let node = Node::new("node_1", " ");

        let error = validate_nodes(&[node]).expect_err("empty node name should fail validation");

        assert!(matches!(error, PipelineValidationError::MissingField(_)));
        assert!(error.to_string().contains("name must not be empty"));
    }

    #[test]
    fn validate_transformations_reuses_node_metadata_guard() {
        let node = Node::new(" ", "Node 1");

        let error = validate_transformations(&[node])
            .expect_err("empty node id should fail before transform validation");

        assert!(matches!(error, PipelineValidationError::MissingField(_)));
        assert!(error.to_string().contains("Node id must not be empty"));
    }

    #[test]
    fn registry_list_failure_fails_closed() {
        let error = collect_valid_transformation_names(Err(
            RegistryError::LockPoisoned,
        ))
        .expect_err("registry list failure should abort validation");

        assert!(matches!(
            error,
            PipelineValidationError::ValidationPrerequisite(_)
        ));
        assert!(error
            .to_string()
            .contains("failed to list registered transformations"));
    }

    #[test]
    fn data_operations_allow_empty_column_shape() {
        let transformation = Transformation::new("Filter", "", "filter rows by params");

        assert!(transformation_column_shape_is_valid(&transformation));
    }

    #[test]
    fn column_operations_reject_empty_column_shape() {
        let transformation = Transformation::new("Trim", "", "trim needs target column");

        assert!(!transformation_column_shape_is_valid(&transformation));
    }

    #[test]
    fn empty_column_operation_fails_closed_without_panic() {
        let mut node = Node::new("node_1", "Node 1");
        node.transformations
            .push(Transformation::new("Trim", "", "trim needs target column"));

        let error = validate_transformations(&[node])
            .expect_err("empty column operation should return validation error");

        assert!(matches!(
            error,
            PipelineValidationError::ColumnValidation(_)
        ));
        assert!(error.to_string().contains("requires a non-empty column"));
    }

    #[test]
    fn semantic_required_params_accept_complete_replace_transform() {
        let mut transformation = Transformation::new("Replace", "name", "replace text");
        transformation.set_param("from".to_string(), "old".to_string());
        transformation.set_param("to".to_string(), "new".to_string());

        validate_transformation_params(&transformation)
            .expect("complete semantic params should pass validation");
    }

    #[test]
    fn semantic_required_params_reject_missing_concatenate_param() {
        let transformation = Transformation::new("Concatenate", "name", "join columns");

        let error = validate_transformation_params(&transformation)
            .expect_err("missing semantic params should fail validation");

        assert!(matches!(error, PipelineValidationError::MissingField(_)));
        assert!(error.to_string().contains("Missing parameters"));
    }

    #[test]
    fn executor_managed_transforms_do_not_require_registry_membership() {
        let mut node = Node::new("split", "Split");
        node.transformations.push(Transformation::new(
            "ConditionalSplit",
            "*",
            "executor-managed split",
        ));

        validate_transformations(&[node])
            .expect("executor-managed transformations should bypass registry membership checks");
    }

    #[test]
    fn injected_builtin_validation_matches_default_wrapper() {
        let mut node = Node::new("node_1", "Node 1");
        let mut transformation = Transformation::new("Replace", "name", "replace text");
        transformation.set_param("from".to_string(), "old".to_string());
        transformation.set_param("to".to_string(), "new".to_string());
        node.transformations.push(transformation);
        let semantics = BuiltinTransformationSemantics::new();

        validate_transformations(&[node.clone()])
            .expect("default validation should accept complete transform");
        validate_transformations_with_semantics(&[node], &semantics)
            .expect("injected built-in validation should accept complete transform");
    }

    #[test]
    fn rejecting_semantics_provider_fails_closed_in_validation() {
        let mut node = Node::new("node_1", "Node 1");
        node.transformations
            .push(Transformation::new("Trim", "name", "trim text"));
        let semantics =
            crate::transformation_semantics::test_support::RejectingTransformationSemantics::new(
                seaglass_types::parsed::TransformationType::Trim,
            );

        let error = validate_transformations_with_semantics(&[node], &semantics)
            .expect_err("missing injected semantics should fail validation");

        assert!(matches!(
            error,
            PipelineValidationError::ValidationPrerequisite(_)
        ));
        assert!(error
            .to_string()
            .contains("missing transformation semantics"));
    }
}
