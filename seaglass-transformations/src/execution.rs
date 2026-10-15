//! Transformation execution: pure dispatch plus fallible listing helpers.
//!
//! r[impl plugin-system.trait-seams.registry-provider]
//! r[verify plugin-system.trait-seams.registry-provider.access]
//! r[verify plugin-system.trait-seams.registry-provider.default-parity]
//! r[verify plugin-system.trait-seams.registry-provider.failure]

use crate::registry::{GlobalTransformationRegistryProvider, TransformationRegistryProvider};
use crate::{RegistryError, TransformationArgs};
use polars::prelude::*;
use seaglass_types::plugin_limits::{
    MAX_COLUMN_NAME_BYTES, MAX_PARAMETERS_PER_TRANSFORMATION, MAX_REGISTRY_ENTRIES,
};
use seaglass_types::{errors::SchemaError, pipeline::Transformation};

fn limit_as_usize(limit: u32) -> usize {
    match usize::try_from(limit) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    }
}

/// Execute a transformation expression through an explicit registry provider.
pub fn execute_transformation_expr_with_provider<P: TransformationRegistryProvider + ?Sized>(
    provider: &P,
    type_name: &str,
    args: &TransformationArgs,
) -> Result<Expr, SchemaError> {
    assert!(!type_name.is_empty());
    assert!(args.params.len() <= limit_as_usize(MAX_PARAMETERS_PER_TRANSFORMATION));
    assert!(args.column.len() <= limit_as_usize(MAX_COLUMN_NAME_BYTES));

    provider.execute_transformation(type_name, args)
}

/// Execute a transformation expression without performing I/O or timing.
pub fn execute_transformation_expr_with_args(
    type_name: &str,
    args: &TransformationArgs,
) -> Result<Expr, SchemaError> {
    #[cfg(target_arch = "wasm32")]
    {
        execute_transformation_expr_with_provider(
            crate::wasm_registry::TransformationService::shared(),
            type_name,
            args,
        )
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let provider = GlobalTransformationRegistryProvider;
        execute_transformation_expr_with_provider(&provider, type_name, args)
    }
}

/// Build `TransformationArgs` and dispatch through the pure execution path.
pub fn execute_transformation_expr(transformation: &Transformation) -> Result<Expr, SchemaError> {
    let params = transformation.params.clone().unwrap_or_default();
    assert!(params.len() <= limit_as_usize(MAX_PARAMETERS_PER_TRANSFORMATION));
    assert!(transformation.column.len() <= limit_as_usize(MAX_COLUMN_NAME_BYTES));

    let args = TransformationArgs {
        column: transformation.column.clone(),
        params,
        where_clause: transformation.where_clause.clone(),
    };

    execute_transformation_expr_with_args(transformation.type_name.as_str(), &args)
}

/// Return available transformation names from an explicit registry provider.
pub fn try_get_available_transformation_names_with_provider<
    P: TransformationRegistryProvider + ?Sized,
>(
    provider: &P,
) -> Result<Vec<String>, RegistryError> {
    let names: Vec<String> = provider
        .list_transformations()?
        .into_iter()
        .map(|metadata| metadata.name)
        .collect();

    assert!(names.len() <= limit_as_usize(MAX_REGISTRY_ENTRIES));
    assert!(names.windows(2).all(|pair| pair[0] <= pair[1]));
    Ok(names)
}

/// Return available transformation names or propagate the registry error.
pub fn try_get_available_transformation_names() -> Result<Vec<String>, RegistryError> {
    #[cfg(target_arch = "wasm32")]
    {
        try_get_available_transformation_names_with_provider(
            crate::wasm_registry::TransformationService::shared(),
        )
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let provider = GlobalTransformationRegistryProvider;
        try_get_available_transformation_names_with_provider(&provider)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{
        ArcTransformation, ComputationalComplexity, ExecutionTimeCategory, MemoryHints,
        MemoryPressure, PerformanceHints, TransformationCategory, TransformationDefinition,
        TransformationMetadata,
    };
    use std::collections::HashMap;
    use std::sync::Arc;

    const PROVIDER_TRANSFORMATION_NAME: &str = "ProviderDummy";
    const MISSING_TRANSFORMATION_NAME: &str = "MissingDummy";
    const TEST_COLUMN: &str = "input";
    const BASE_MEMORY_OVERHEAD_PER_ROW: u32 = 8;
    const SORTED_WINDOW_SIZE: usize = 2;
    const TEMPORARY_OVERHEAD_FACTOR: f64 = 1.0;

    #[test]
    fn execution_core_source_has_no_file_io_or_timing() {
        let source = include_str!("execution.rs");
        let file_read_needle = ["read_to", "_string"].concat();
        let instant_call_needle = ["Instant", "::now"].concat();
        let std_fs_needle = ["std", "::fs"].concat();
        let web_time_needle = ["web_time", "::Instant"].concat();

        assert!(!source.contains(&file_read_needle));
        assert!(!source.contains(&instant_call_needle));
        assert!(!source.contains(&std_fs_needle));
        assert!(!source.contains(&web_time_needle));
    }

    #[test]
    fn provider_backed_execution_uses_in_memory_provider() {
        let provider = InMemoryProvider::new();
        let args = test_args();
        let result = execute_transformation_expr_with_provider(
            &provider,
            PROVIDER_TRANSFORMATION_NAME,
            &args,
        );

        assert!(
            result.is_ok(),
            "provider-backed execution should pass: {result:?}"
        );
    }

    #[test]
    fn provider_backed_listing_uses_in_memory_provider() {
        let provider = InMemoryProvider::new();
        let names = try_get_available_transformation_names_with_provider(&provider)
            .expect("in-memory provider should list transformations");

        assert_eq!(names, vec![PROVIDER_TRANSFORMATION_NAME.to_string()]);
    }

    #[test]
    fn default_available_names_wrapper_uses_platform_provider() {
        crate::init::try_init_builtin_transformations()
            .expect("built-in transformations should initialize for default provider parity");
        let names = try_get_available_transformation_names()
            .expect("default provider wrapper should list transformations");

        assert!(!names.is_empty());
        assert!(names
            .windows(SORTED_WINDOW_SIZE)
            .all(|pair| pair[0] <= pair[1]));
    }

    #[test]
    fn missing_provider_transformation_reports_available_names() {
        let provider = InMemoryProvider::new();
        let args = test_args();
        let error = execute_transformation_expr_with_provider(
            &provider,
            MISSING_TRANSFORMATION_NAME,
            &args,
        )
        .expect_err("missing provider transformation should fail");
        let message = error.to_string();

        assert!(message.contains(MISSING_TRANSFORMATION_NAME));
        assert!(message.contains(PROVIDER_TRANSFORMATION_NAME));
    }

    #[test]
    fn failing_provider_listing_error_propagates() {
        let error = try_get_available_transformation_names_with_provider(&FailingProvider)
            .expect_err("failing provider should propagate listing errors");

        assert!(matches!(error, RegistryError::LockPoisoned));
    }

    #[test]
    fn failing_provider_execution_error_is_structured() {
        let args = test_args();
        let error = execute_transformation_expr_with_provider(
            &FailingProvider,
            PROVIDER_TRANSFORMATION_NAME,
            &args,
        )
        .expect_err("failing provider should reject execution");

        assert!(
            error.to_string().contains("Registry lock poisoned"),
            "schema error should include provider failure: {error}"
        );
    }

    fn test_args() -> TransformationArgs {
        TransformationArgs {
            column: TEST_COLUMN.to_string(),
            params: HashMap::new(),
            where_clause: None,
        }
    }

    struct InMemoryProvider {
        transformation: ArcTransformation,
    }

    impl InMemoryProvider {
        fn new() -> Self {
            Self {
                transformation: Arc::new(DummyTransformation),
            }
        }
    }

    impl TransformationRegistryProvider for InMemoryProvider {
        fn get_transformation(
            &self,
            name: &str,
        ) -> Result<Option<ArcTransformation>, RegistryError> {
            if name == PROVIDER_TRANSFORMATION_NAME {
                return Ok(Some(Arc::clone(&self.transformation)));
            }

            Ok(None)
        }

        fn list_transformations(&self) -> Result<Vec<TransformationMetadata>, RegistryError> {
            Ok(vec![self.transformation.metadata()])
        }

        fn list_transformations_by_category(
            &self,
            category: &TransformationCategory,
        ) -> Result<Vec<TransformationMetadata>, RegistryError> {
            let metadata = self.transformation.metadata();
            if metadata.category == *category {
                return Ok(vec![metadata]);
            }

            Ok(Vec::new())
        }
    }

    struct FailingProvider;

    impl TransformationRegistryProvider for FailingProvider {
        fn get_transformation(
            &self,
            _name: &str,
        ) -> Result<Option<ArcTransformation>, RegistryError> {
            Err(RegistryError::LockPoisoned)
        }

        fn list_transformations(&self) -> Result<Vec<TransformationMetadata>, RegistryError> {
            Err(RegistryError::LockPoisoned)
        }

        fn list_transformations_by_category(
            &self,
            _category: &TransformationCategory,
        ) -> Result<Vec<TransformationMetadata>, RegistryError> {
            Err(RegistryError::LockPoisoned)
        }
    }

    struct DummyTransformation;

    impl TransformationDefinition for DummyTransformation {
        fn metadata(&self) -> TransformationMetadata {
            TransformationMetadata {
                name: PROVIDER_TRANSFORMATION_NAME.to_string(),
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
                    base_overhead_per_row: BASE_MEMORY_OVERHEAD_PER_ROW,
                    temporary_overhead_factor: TEMPORARY_OVERHEAD_FACTOR,
                    streaming_friendly: true,
                    memory_pressure: MemoryPressure::Low,
                    cache_intermediate: false,
                },
            }
        }

        fn execute(&self, _args: &TransformationArgs) -> Result<Expr, SchemaError> {
            Ok(lit(PROVIDER_TRANSFORMATION_NAME))
        }
    }
}
