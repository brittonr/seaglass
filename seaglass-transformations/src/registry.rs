//! Transformation registry: types, traits, global state, and query functions.
//!
//! Metadata definitions are re-exported from `seaglass-registry-model`.
//! Execution traits remain on `seaglass-types` during migration.
//! This module adds the global registry and deterministic query helpers.

pub use seaglass_registry_model::RegistryOutputMode as OutputMode;
pub use seaglass_registry_model::{
    ComputationalComplexity, Example, ExecutionTimeCategory, MemoryHints, MemoryPressure,
    ParameterDef, ParameterType, ParameterValidation, PerformanceHints, RegistryColumnType,
    RegistryError, RegistryOutputMode, TransformationArgs, TransformationCategory,
    TransformationMetadata, UiHint, ValidationRule,
};
pub use seaglass_types::errors::{ParamValidationError, SchemaError};
pub use seaglass_types::registry::{
    ArcTransformation, BoxedTransformation, TransformationDefinition, TransformationRegistry,
};

use polars::prelude::Expr;
use seaglass_registry_model::limits::{MAX_REGISTRY_ENTRIES, MAX_TRANSFORMATION_NAME_BYTES};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

fn lock_poisoned<T>(_: std::sync::PoisonError<T>) -> RegistryError {
    RegistryError::LockPoisoned
}

type RegistryMap = HashMap<String, ArcTransformation>;
type RegistryStorage = RwLock<RegistryMap>;

fn limit_as_usize(limit: u32) -> usize {
    match usize::try_from(limit) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    }
}

/// Focused registry provider seam for execution and listing code.
pub trait TransformationRegistryProvider {
    /// Look up a transformation by name.
    fn get_transformation(&self, name: &str) -> Result<Option<ArcTransformation>, RegistryError>;

    /// List all transformations in deterministic name order.
    fn list_transformations(&self) -> Result<Vec<TransformationMetadata>, RegistryError>;

    /// List transformations by category in deterministic name order.
    fn list_transformations_by_category(
        &self,
        category: &TransformationCategory,
    ) -> Result<Vec<TransformationMetadata>, RegistryError>;

    /// Execute a transformation through this provider.
    fn execute_transformation(
        &self,
        name: &str,
        args: &TransformationArgs,
    ) -> Result<Expr, SchemaError> {
        let transformation = self
            .get_transformation(name)
            .map_err(registry_error_to_schema_error)?;
        let Some(transformation) = transformation else {
            return Err(build_provider_transformation_not_found_error(self, name));
        };
        transformation.execute(args)
    }
}

/// Native adapter around the process-global transformation registry.
pub struct GlobalTransformationRegistryProvider;

impl TransformationRegistryProvider for GlobalTransformationRegistryProvider {
    fn get_transformation(&self, name: &str) -> Result<Option<ArcTransformation>, RegistryError> {
        get_transformation(name)
    }

    fn list_transformations(&self) -> Result<Vec<TransformationMetadata>, RegistryError> {
        list_transformations()
    }

    fn list_transformations_by_category(
        &self,
        category: &TransformationCategory,
    ) -> Result<Vec<TransformationMetadata>, RegistryError> {
        list_transformations_by_category(category)
    }
}

fn registry_error_to_schema_error(error: RegistryError) -> SchemaError {
    SchemaError::InvalidTransformationType(error.to_string())
}

fn build_provider_transformation_not_found_error<P: TransformationRegistryProvider + ?Sized>(
    provider: &P,
    name: &str,
) -> SchemaError {
    let (hint, available_transformations) = match provider.list_transformations() {
        Ok(metadata) => {
            let names: Vec<String> = metadata.into_iter().map(|metadata| metadata.name).collect();
            (
                seaglass_transform_polars::did_you_mean(name, &names),
                available_transformations_message(names),
            )
        }
        Err(error) => (
            String::new(),
            format!("\nCould not retrieve available transformations: {error}"),
        ),
    };

    SchemaError::InvalidTransformationType(format!(
        "Unknown transformation type '{name}'{hint}{available_transformations}"
    ))
}

fn available_transformations_message(names: Vec<String>) -> String {
    if names.is_empty() {
        return "\nNo transformations available. The registry may not be initialized.".to_string();
    }

    format!(
        "\nAvailable transformations: {}\nUse 'seaglass-cli list-transformations' to see all available transformations with descriptions.",
        names.join(", ")
    )
}

fn get_registry() -> &'static RegistryStorage {
    static REGISTRY: std::sync::OnceLock<RegistryStorage> = std::sync::OnceLock::new();
    REGISTRY
        .get_or_init(|| RwLock::new(HashMap::with_capacity(limit_as_usize(MAX_REGISTRY_ENTRIES))))
}

fn registration_failed(name: &str, reason: impl Into<String>) -> RegistryError {
    RegistryError::RegistrationFailed {
        name: name.to_string(),
        reason: reason.into(),
    }
}

pub(crate) fn register_transformation_in_storage(
    registry: &mut RegistryMap,
    name: &str,
    transformation: BoxedTransformation,
) -> Result<(), RegistryError> {
    if name.is_empty() {
        return Err(registration_failed(
            name,
            "transformation name must not be empty",
        ));
    }
    if name.len() > limit_as_usize(MAX_TRANSFORMATION_NAME_BYTES) {
        return Err(registration_failed(
            name,
            format!(
                "transformation name exceeds {} bytes",
                MAX_TRANSFORMATION_NAME_BYTES
            ),
        ));
    }
    if registry.contains_key(name) {
        return Err(registration_failed(name, "duplicate transformation name"));
    }
    if registry.len() >= limit_as_usize(MAX_REGISTRY_ENTRIES) {
        return Err(registration_failed(
            name,
            format!("registry capacity {} reached", MAX_REGISTRY_ENTRIES),
        ));
    }

    assert!(registry.len() < limit_as_usize(MAX_REGISTRY_ENTRIES));
    let previous = registry.insert(name.to_string(), Arc::from(transformation));
    assert!(previous.is_none());
    assert!(registry.contains_key(name));
    assert!(registry.len() <= limit_as_usize(MAX_REGISTRY_ENTRIES));
    Ok(())
}

pub(crate) fn sorted_metadata(registry: &RegistryMap) -> Vec<TransformationMetadata> {
    let metadata: Vec<TransformationMetadata> = registry
        .values()
        .map(|transformation| transformation.metadata())
        .collect();
    match seaglass_registry_model::validated_transformation_metadata_inventory(&metadata) {
        Ok(sorted) => sorted,
        Err(_) => seaglass_registry_model::sorted_transformation_metadata(&metadata),
    }
}

pub(crate) fn sorted_metadata_by_category(
    registry: &RegistryMap,
    category: &TransformationCategory,
) -> Vec<TransformationMetadata> {
    let metadata: Vec<TransformationMetadata> = registry
        .values()
        .map(|transformation| transformation.metadata())
        .collect();
    seaglass_registry_model::sorted_transformation_metadata_by_category(&metadata, category)
}

/// Register a transformation in the global registry.
pub fn register_transformation(
    name: &str,
    transformation: BoxedTransformation,
) -> Result<(), RegistryError> {
    let metadata = transformation.metadata();
    assert_eq!(metadata.name, name);
    assert!(metadata.name.len() <= limit_as_usize(MAX_TRANSFORMATION_NAME_BYTES));

    let mut registry = get_registry().write().map_err(lock_poisoned)?;
    register_transformation_in_storage(&mut registry, name, transformation)
}

/// Check an inventory name without constructing its metadata or cloning its definition.
pub(crate) fn contains_transformation_name(name: &str) -> Result<bool, RegistryError> {
    let registry = get_registry().read().map_err(lock_poisoned)?;
    Ok(registry.contains_key(name))
}

/// Get a transformation from the registry.
pub fn get_transformation(name: &str) -> Result<Option<ArcTransformation>, RegistryError> {
    let registry = get_registry().read().map_err(lock_poisoned)?;
    let transformation = registry.get(name).cloned();

    if let Some(transformation) = transformation.as_ref() {
        let metadata = transformation.metadata();
        assert_eq!(metadata.name, name);
        assert!(metadata.name.len() <= limit_as_usize(MAX_TRANSFORMATION_NAME_BYTES));
    }

    Ok(transformation)
}

/// List all registered transformations in deterministic name order.
pub fn list_transformations() -> Result<Vec<TransformationMetadata>, RegistryError> {
    let registry = get_registry().read().map_err(lock_poisoned)?;
    let transformations = sorted_metadata(&registry);
    assert!(transformations.len() <= limit_as_usize(MAX_REGISTRY_ENTRIES));
    assert!(transformations
        .windows(2)
        .all(|pair| pair[0].name <= pair[1].name));
    Ok(transformations)
}

/// List transformations by category in deterministic name order.
pub fn list_transformations_by_category(
    category: &TransformationCategory,
) -> Result<Vec<TransformationMetadata>, RegistryError> {
    let registry = get_registry().read().map_err(lock_poisoned)?;
    let transformations = sorted_metadata_by_category(&registry, category);
    assert!(transformations.len() <= limit_as_usize(MAX_REGISTRY_ENTRIES));
    assert!(transformations
        .iter()
        .all(|metadata| &metadata.category == category));
    assert!(transformations
        .windows(2)
        .all(|pair| pair[0].name <= pair[1].name));
    Ok(transformations)
}

#[cfg(test)]
mod tests {
    use super::*;
    use polars::prelude::*;
    use seaglass_types::errors::SchemaError;

    const SORTED_TEST_ENTRY_COUNT: usize = 2;
    const CATEGORY_TEST_TOTAL_COUNT: usize = 3;
    const CATEGORY_TEST_MATCHING_COUNT: usize = 2;

    struct DummyTransformation {
        name: &'static str,
        category: TransformationCategory,
    }

    impl TransformationDefinition for DummyTransformation {
        fn metadata(&self) -> TransformationMetadata {
            TransformationMetadata {
                name: self.name.to_string(),
                category: self.category.clone(),
                description: String::new(),
                parameters: Vec::new(),
                output_modes: Vec::new(),
                examples: Vec::new(),
                validation_rules: Vec::new(),
                performance_hints: PerformanceHints {
                    complexity: ComputationalComplexity::Linear,
                    parallel_safe: true,
                    cache_friendly: true,
                    execution_time: ExecutionTimeCategory::Fast,
                    io_bound: false,
                },
                memory_hints: MemoryHints {
                    base_overhead_per_row: 8,
                    temporary_overhead_factor: 1.0,
                    streaming_friendly: true,
                    memory_pressure: MemoryPressure::Low,
                    cache_intermediate: false,
                },
            }
        }

        fn execute(&self, _args: &TransformationArgs) -> Result<Expr, SchemaError> {
            Ok(lit(self.name))
        }
    }

    fn dummy(name: &'static str, category: TransformationCategory) -> BoxedTransformation {
        Box::new(DummyTransformation { name, category })
    }

    #[test]
    fn register_transformation_rejects_duplicate_names() {
        let mut registry = RegistryMap::new();
        register_transformation_in_storage(
            &mut registry,
            "Alpha",
            dummy("Alpha", TransformationCategory::String),
        )
        .unwrap();

        let err = register_transformation_in_storage(
            &mut registry,
            "Alpha",
            dummy("AlphaDuplicate", TransformationCategory::String),
        )
        .unwrap_err();

        assert!(matches!(err, RegistryError::RegistrationFailed { .. }));
        assert!(err.to_string().contains("duplicate transformation name"));
    }

    #[test]
    fn register_transformation_rejects_registry_overflow() {
        let mut registry = RegistryMap::with_capacity(limit_as_usize(MAX_REGISTRY_ENTRIES));
        for index in 0..MAX_REGISTRY_ENTRIES {
            let name = format!("T{index}");
            register_transformation_in_storage(
                &mut registry,
                &name,
                dummy("Placeholder", TransformationCategory::String),
            )
            .unwrap();
        }

        let err = register_transformation_in_storage(
            &mut registry,
            "Overflow",
            dummy("Overflow", TransformationCategory::String),
        )
        .unwrap_err();

        assert!(err.to_string().contains("registry capacity"));
    }

    #[test]
    fn list_transformations_is_sorted_by_name() {
        let mut registry = RegistryMap::with_capacity(SORTED_TEST_ENTRY_COUNT);
        debug_assert!(registry.is_empty());
        debug_assert!(registry.capacity() >= SORTED_TEST_ENTRY_COUNT);

        register_transformation_in_storage(
            &mut registry,
            "Zulu",
            dummy("Zulu", TransformationCategory::String),
        )
        .unwrap();
        register_transformation_in_storage(
            &mut registry,
            "Alpha",
            dummy("Alpha", TransformationCategory::String),
        )
        .unwrap();

        let names: Vec<String> = sorted_metadata(&registry)
            .into_iter()
            .map(|metadata| metadata.name)
            .collect();

        assert_eq!(names.len(), SORTED_TEST_ENTRY_COUNT);
        assert_eq!(names, vec!["Alpha".to_string(), "Zulu".to_string()]);
    }

    #[test]
    fn list_transformations_by_category_is_sorted_by_name() {
        let mut registry = RegistryMap::with_capacity(CATEGORY_TEST_TOTAL_COUNT);
        debug_assert!(registry.is_empty());
        debug_assert!(registry.capacity() >= CATEGORY_TEST_TOTAL_COUNT);

        register_transformation_in_storage(
            &mut registry,
            "Zulu",
            dummy("Zulu", TransformationCategory::Numeric),
        )
        .unwrap();
        register_transformation_in_storage(
            &mut registry,
            "Alpha",
            dummy("Alpha", TransformationCategory::Numeric),
        )
        .unwrap();
        register_transformation_in_storage(
            &mut registry,
            "Beta",
            dummy("Beta", TransformationCategory::String),
        )
        .unwrap();

        let names: Vec<String> =
            sorted_metadata_by_category(&registry, &TransformationCategory::Numeric)
                .into_iter()
                .map(|metadata| metadata.name)
                .collect();

        assert_eq!(registry.len(), CATEGORY_TEST_TOTAL_COUNT);
        assert_eq!(names.len(), CATEGORY_TEST_MATCHING_COUNT);
        assert_eq!(names, vec!["Alpha".to_string(), "Zulu".to_string()]);
    }
}
