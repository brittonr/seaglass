//! Functional core: WASM transformation registry without global state.
//!
//! This module provides a deterministic registry for WASM paths and a
//! shared transformation service reused across calls.

use crate::builtin_inventory::{builtin_transformation_groups, BuiltinTransformationGroup};
use crate::registry::{
    register_transformation_in_storage, sorted_metadata, sorted_metadata_by_category,
    ArcTransformation, BoxedTransformation, RegistryError, TransformationArgs,
    TransformationCategory, TransformationMetadata, TransformationRegistryProvider,
};
use polars::prelude::*;
use seaglass_types::errors::SchemaError;
use seaglass_types::plugin_limits::{
    MAX_COLUMN_NAME_BYTES, MAX_PARAMETERS_PER_TRANSFORMATION, MAX_REGISTRY_ENTRIES,
};
use std::collections::HashMap;
use std::sync::OnceLock;

fn limit_as_usize(limit: u32) -> usize {
    match usize::try_from(limit) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    }
}

/// WASM-friendly transformation registry that avoids process-global mutable state.
#[derive(Clone)]
pub struct WasmTransformationRegistry {
    transformations: HashMap<String, ArcTransformation>,
}

impl WasmTransformationRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self {
            transformations: HashMap::with_capacity(limit_as_usize(MAX_REGISTRY_ENTRIES)),
        }
    }

    /// Create a registry with default transformations pre-registered.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::no_panic,
            reason = "fail-fast WASM registry bootstrap preserves deterministic startup semantics"
        )
    )]
    pub fn with_defaults() -> Self {
        match Self::try_with_defaults() {
            Ok(registry) => registry,
            Err(error) => panic!("failed to initialize WASM transformation registry: {error}"),
        }
    }

    /// Create a registry with default transformations pre-registered.
    pub fn try_with_defaults() -> Result<Self, RegistryError> {
        let mut registry = Self::new();
        let failures = registry.register_builtin_transformations();
        Self::registry_or_default_error(registry, failures)
    }

    fn registry_or_default_error(
        registry: Self,
        failures: Vec<(String, RegistryError)>,
    ) -> Result<Self, RegistryError> {
        if failures.is_empty() {
            registry.ensure_canonical_defaults()?;
            return Ok(registry);
        }

        let details = failures
            .into_iter()
            .map(|(name, error)| format!("{name}: {error}"))
            .collect::<Vec<_>>()
            .join(", ");
        Err(RegistryError::RegistrationFailed {
            name: "wasm builtins".to_string(),
            reason: details,
        })
    }

    fn ensure_canonical_defaults(&self) -> Result<(), RegistryError> {
        let mut missing = Vec::new();
        let mut expected_count = 0;
        for name in crate::wasm_init::builtin_transformation_names() {
            expected_count += 1;
            if !self.transformations.contains_key(name) {
                missing.push(name);
            }
        }
        if missing.is_empty() && self.transformations.len() == expected_count {
            return Ok(());
        }

        let mut unexpected = Vec::new();
        for name in self.transformations.keys() {
            if !crate::wasm_init::builtin_transformation_names()
                .any(|expected| expected == name.as_str())
            {
                unexpected.push(name.as_str());
            }
        }
        unexpected.sort_unstable();
        Err(RegistryError::RegistrationFailed {
            name: "wasm builtins".to_string(),
            reason: format!(
                "canonical inventory mismatch: missing [{}]; unexpected [{}]",
                missing.join(", "),
                unexpected.join(", ")
            ),
        })
    }

    /// Register all built-in transformations, collecting failures.
    fn register_builtin_transformations(&mut self) -> Vec<(String, RegistryError)> {
        let groups = builtin_transformation_groups();
        let mut failures = Vec::with_capacity(groups.len());
        for group in groups {
            failures.extend(self.register_builtin_group(*group));
        }
        failures
    }

    fn register_builtin_group(
        &mut self,
        group: BuiltinTransformationGroup,
    ) -> Vec<(String, RegistryError)> {
        match group {
            BuiltinTransformationGroup::String => self.register_string_transformations(),
            BuiltinTransformationGroup::Numeric => self.register_numeric_transformations(),
            BuiltinTransformationGroup::Datetime => self.register_datetime_transformations(),
            BuiltinTransformationGroup::Data => self.register_data_transformations(),
            BuiltinTransformationGroup::Conditional => self.register_conditional_transformations(),
            BuiltinTransformationGroup::Regex => self.register_regex_transformations(),
            BuiltinTransformationGroup::Type => self.register_type_transformations(),
        }
    }

    /// Register a batch of named transformations, collecting failures.
    fn register_batch(
        &mut self,
        transformations: Vec<(&str, BoxedTransformation)>,
    ) -> Vec<(String, RegistryError)> {
        let mut failures = Vec::with_capacity(transformations.len());
        for (name, transformation) in transformations {
            if let Err(error) = self.register(name, transformation) {
                failures.push((name.to_string(), error));
            }
        }
        failures
    }

    /// Register the same string definitions used by native.
    pub fn register_string_transformations(&mut self) -> Vec<(String, RegistryError)> {
        self.register_batch(
            seaglass_transform_polars::implementations::string_ops::string_transformations(),
        )
    }

    /// Register numeric transformations.
    pub fn register_numeric_transformations(&mut self) -> Vec<(String, RegistryError)> {
        use crate::numeric_macro_registry;

        let mut failures = Vec::with_capacity(10);
        match numeric_macro_registry::get_all_numeric_transformations() {
            Ok(transformations) => {
                for (name, transformation) in transformations {
                    if let Err(error) = self.register(&name, transformation) {
                        failures.push((name, error));
                    }
                }
            }
            Err(error) => failures.push(("numeric_macro_registry".to_string(), error)),
        }
        failures
    }

    /// Register the same datetime definitions used by native.
    pub fn register_datetime_transformations(&mut self) -> Vec<(String, RegistryError)> {
        self.register_batch(
            seaglass_transform_polars::implementations::datetime_ops::datetime_transformations(),
        )
    }

    /// Register the same data definitions used by native.
    pub fn register_data_transformations(&mut self) -> Vec<(String, RegistryError)> {
        self.register_batch(
            seaglass_transform_polars::implementations::data_ops::data_transformations(),
        )
    }

    /// Register the same conditional definitions used by native.
    pub fn register_conditional_transformations(&mut self) -> Vec<(String, RegistryError)> {
        self.register_batch(
            seaglass_transform_polars::implementations::conditional_ops::conditional_transformations(),
        )
    }

    /// Register the same regex definitions used by native.
    pub fn register_regex_transformations(&mut self) -> Vec<(String, RegistryError)> {
        self.register_batch(
            seaglass_transform_polars::implementations::regex_ops::regex_transformations(),
        )
    }

    /// Register the same type definitions used by native.
    pub fn register_type_transformations(&mut self) -> Vec<(String, RegistryError)> {
        self.register_batch(
            seaglass_transform_polars::implementations::type_ops::type_transformations(),
        )
    }

    /// Register a transformation.
    pub fn register(
        &mut self,
        name: &str,
        transformation: BoxedTransformation,
    ) -> Result<(), RegistryError> {
        register_transformation_in_storage(&mut self.transformations, name, transformation)
    }

    /// Get a transformation by name.
    pub fn get(&self, name: &str) -> Option<ArcTransformation> {
        self.transformations.get(name).cloned()
    }

    /// List all transformations in deterministic name order.
    pub fn list(&self) -> Vec<TransformationMetadata> {
        sorted_metadata(&self.transformations)
    }

    /// List transformations by category in deterministic name order.
    pub fn list_by_category(
        &self,
        category: &TransformationCategory,
    ) -> Vec<TransformationMetadata> {
        sorted_metadata_by_category(&self.transformations, category)
    }

    /// Get the number of registered transformations.
    pub fn len(&self) -> u32 {
        let count = self.transformations.len();
        debug_assert!(count <= limit_as_usize(MAX_REGISTRY_ENTRIES));
        match u32::try_from(count) {
            Ok(value) => value,
            Err(_) => u32::MAX,
        }
    }

    /// Check if the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.transformations.is_empty()
    }

    /// Clear all transformations.
    pub fn clear(&mut self) {
        self.transformations.clear();
    }
}

impl Default for WasmTransformationRegistry {
    fn default() -> Self {
        Self::with_defaults()
    }
}

impl TransformationRegistryProvider for WasmTransformationRegistry {
    fn get_transformation(&self, name: &str) -> Result<Option<ArcTransformation>, RegistryError> {
        Ok(self.get(name))
    }

    fn list_transformations(&self) -> Result<Vec<TransformationMetadata>, RegistryError> {
        Ok(self.list())
    }

    fn list_transformations_by_category(
        &self,
        category: &TransformationCategory,
    ) -> Result<Vec<TransformationMetadata>, RegistryError> {
        Ok(self.list_by_category(category))
    }
}

/// Transformation service that uses the WASM registry.
pub struct TransformationService {
    registry: WasmTransformationRegistry,
}

impl TransformationService {
    /// Create a new transformation service with default transformations.
    pub fn new() -> Self {
        Self {
            registry: WasmTransformationRegistry::with_defaults(),
        }
    }

    /// Return a shared once-initialized service instance.
    pub fn shared() -> &'static Self {
        static SHARED_SERVICE: OnceLock<TransformationService> = OnceLock::new();
        SHARED_SERVICE.get_or_init(Self::new)
    }

    /// Create a transformation service with a custom registry.
    pub fn with_registry(registry: WasmTransformationRegistry) -> Self {
        Self { registry }
    }

    /// Execute a transformation by name.
    pub fn execute(&self, name: &str, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        assert!(!name.is_empty());
        assert!(args.params.len() <= limit_as_usize(MAX_PARAMETERS_PER_TRANSFORMATION));
        assert!(args.column.len() <= limit_as_usize(MAX_COLUMN_NAME_BYTES));

        let transformation = self.registry.get(name).ok_or_else(|| {
            SchemaError::InvalidTransformationType(format!("Transformation '{name}' not found"))
        })?;

        transformation
            .validate_params(&args.params)
            .map_err(|error| SchemaError::ConfigurationError(error.to_string()))?;
        transformation.execute(args)
    }

    /// Get transformation metadata.
    pub fn get_metadata(&self, name: &str) -> Option<TransformationMetadata> {
        self.registry
            .get(name)
            .map(|transformation| transformation.metadata())
    }

    /// List all available transformations.
    pub fn list_all(&self) -> Vec<TransformationMetadata> {
        self.registry.list()
    }

    /// List transformations by category.
    pub fn list_by_category(
        &self,
        category: &TransformationCategory,
    ) -> Vec<TransformationMetadata> {
        self.registry.list_by_category(category)
    }

    /// Register a custom transformation.
    pub fn register_custom(
        &mut self,
        name: &str,
        transformation: BoxedTransformation,
    ) -> Result<(), RegistryError> {
        self.registry.register(name, transformation)
    }
}

impl Default for TransformationService {
    fn default() -> Self {
        Self::new()
    }
}

impl TransformationRegistryProvider for TransformationService {
    fn get_transformation(&self, name: &str) -> Result<Option<ArcTransformation>, RegistryError> {
        Ok(self.registry.get(name))
    }

    fn list_transformations(&self) -> Result<Vec<TransformationMetadata>, RegistryError> {
        Ok(self.list_all())
    }

    fn list_transformations_by_category(
        &self,
        category: &TransformationCategory,
    ) -> Result<Vec<TransformationMetadata>, RegistryError> {
        Ok(self.list_by_category(category))
    }

    fn execute_transformation(
        &self,
        name: &str,
        args: &TransformationArgs,
    ) -> Result<Expr, SchemaError> {
        TransformationService::execute(self, name, args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{
        ComputationalComplexity, ExecutionTimeCategory, MemoryHints, MemoryPressure,
        PerformanceHints, TransformationArgs, TransformationDefinition, UiHint,
    };
    use seaglass_types::errors::SchemaError;

    const SQL_QUERY_TRANSFORMATION_NAME: &str = "SqlQuery";
    const MISSING_TRANSFORMATION_NAME: &str = "MissingSqlQuery";

    struct DummyTransformation {
        name: &'static str,
    }

    impl TransformationDefinition for DummyTransformation {
        fn metadata(&self) -> TransformationMetadata {
            TransformationMetadata {
                name: self.name.to_string(),
                category: TransformationCategory::String,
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

    fn dummy(name: &'static str) -> BoxedTransformation {
        Box::new(DummyTransformation { name })
    }

    #[test]
    fn wasm_registry_rejects_duplicate_names() {
        let mut registry = WasmTransformationRegistry::new();
        registry.register("Alpha", dummy("Alpha")).unwrap();

        let err = registry.register("Alpha", dummy("AlphaAgain")).unwrap_err();

        assert!(err.to_string().contains("duplicate transformation name"));
    }

    #[test]
    fn wasm_registry_rejects_overflow() {
        let mut registry = WasmTransformationRegistry::new();
        for index in 0..MAX_REGISTRY_ENTRIES {
            let name = format!("T{index}");
            registry.register(&name, dummy("Placeholder")).unwrap();
        }

        let err = registry
            .register("Overflow", dummy("Overflow"))
            .unwrap_err();

        assert!(err.to_string().contains("registry capacity"));
    }

    #[test]
    fn wasm_registry_lists_transformations_in_sorted_order() {
        let mut registry = WasmTransformationRegistry::new();
        registry.register("Zulu", dummy("Zulu")).unwrap();
        registry.register("Alpha", dummy("Alpha")).unwrap();

        let names: Vec<String> = registry
            .list()
            .into_iter()
            .map(|metadata| metadata.name)
            .collect();

        assert_eq!(names, vec!["Alpha".to_string(), "Zulu".to_string()]);
    }

    #[test]
    fn wasm_default_failures_return_structured_error() {
        let registry = WasmTransformationRegistry::new();
        let result = WasmTransformationRegistry::registry_or_default_error(
            registry,
            vec![(
                "Replace".to_string(),
                RegistryError::RegistrationFailed {
                    name: "Replace".to_string(),
                    reason: "duplicate transformation name".to_string(),
                },
            )],
        );
        let Err(error) = result else {
            panic!("synthetic WASM default failure should be returned as an error");
        };

        let message = error.to_string();
        assert!(message.contains("wasm builtins"));
        assert!(message.contains("Replace"));
        assert!(message.contains("duplicate transformation name"));
    }

    #[test]
    fn wasm_defaults_reject_missing_and_unexpected_canonical_names() {
        let mut missing = WasmTransformationRegistry::try_with_defaults().unwrap();
        missing.transformations.remove("PadRight").unwrap();
        let error = WasmTransformationRegistry::registry_or_default_error(missing, Vec::new())
            .err()
            .expect("missing canonical transformation must fail startup");
        assert!(error.to_string().contains("missing [PadRight]"));

        let mut unexpected = WasmTransformationRegistry::try_with_defaults().unwrap();
        unexpected.register("PluginOnly", dummy("PluginOnly")).unwrap();
        let error = WasmTransformationRegistry::registry_or_default_error(unexpected, Vec::new())
            .err()
            .expect("unexpected WASM default transformation must fail startup");
        assert!(error.to_string().contains("unexpected [PluginOnly]"));
    }

    #[test]
    fn wasm_default_registry_covers_builtin_inventory_groups() {
        let registry = WasmTransformationRegistry::with_defaults();
        let categories = registry
            .list()
            .iter()
            .filter_map(|metadata| category_label(&metadata.category))
            .collect::<std::collections::BTreeSet<_>>();

        for group in builtin_transformation_groups() {
            assert!(
                categories.contains(group.label()),
                "WASM defaults should include {} transformations",
                group.label()
            );
        }
    }

    fn category_label(category: &TransformationCategory) -> Option<&'static str> {
        match category {
            TransformationCategory::String => Some("string"),
            TransformationCategory::Numeric => Some("numeric"),
            TransformationCategory::DateTime => Some("datetime"),
            TransformationCategory::Data => Some("data"),
            TransformationCategory::Conditional => Some("conditional"),
            TransformationCategory::Regex => Some("regex"),
            TransformationCategory::DataType => Some("type"),
            TransformationCategory::Custom(_) => None,
        }
    }

    #[test]
    fn wasm_default_registry_includes_sql_query_editor_metadata() {
        let registry = WasmTransformationRegistry::with_defaults();

        let transformation = registry.get(SQL_QUERY_TRANSFORMATION_NAME);
        assert!(
            transformation.is_some(),
            "SqlQuery should be registered for WASM UI metadata"
        );
        let Some(transformation) = transformation else {
            return;
        };
        let metadata = transformation.metadata();
        let has_sql_editor = metadata
            .parameters
            .iter()
            .any(|parameter| parameter.ui_hint == UiHint::SqlQueryEditor);

        assert!(has_sql_editor, "SqlQuery should render SQL editor metadata");
    }

    #[test]
    fn wasm_default_registry_rejects_missing_sql_query_name() {
        let registry = WasmTransformationRegistry::with_defaults();

        let missing = registry.get(MISSING_TRANSFORMATION_NAME);

        assert!(missing.is_none());
    }
}
