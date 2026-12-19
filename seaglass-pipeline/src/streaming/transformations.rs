use crate::executor::ExecutorError;
use crate::schema::Transformation;
use crate::transformation_semantics::{BuiltinTransformationSemantics, TransformationSemantics};
use polars::prelude::*;
use seaglass_sql::WhereClauseAdapter;
use seaglass_types::parsed::TransformationType;

/// Executor for applying transformations in streaming mode.
///
/// This executor leverages the main transformation registry to support all
/// streaming-compatible transformations automatically. Only transformations
/// that require the full dataset (like Sort, Deduplicate) are blocked.
pub struct StreamingTransformationExecutor;

impl Default for StreamingTransformationExecutor {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamingTransformationExecutor {
    pub fn try_new() -> Result<Self, ExecutorError> {
        crate::transformation_bridge::try_init_transformations()?;
        Ok(Self)
    }

    pub fn new() -> Self {
        crate::transformation_bridge::init_transformations();
        Self
    }

    /// Check if a transformation is compatible with streaming mode using built-in semantics.
    pub fn is_streaming_compatible(transformation_type: &str) -> bool {
        Self::is_streaming_compatible_with_semantics(
            transformation_type,
            &BuiltinTransformationSemantics::new(),
        )
    }

    /// Check if a transformation is compatible with streaming mode using an explicit semantics provider.
    pub fn is_streaming_compatible_with_semantics<S>(
        transformation_type: &str,
        semantics: &S,
    ) -> bool
    where
        S: TransformationSemantics,
    {
        let parsed = match transformation_type.parse::<TransformationType>() {
            Ok(parsed) => parsed,
            Err(error) => match error {},
        };

        semantics.streaming_compatibility(&parsed).is_compatible()
    }

    /// Apply a list of transformations to a lazy frame using built-in semantics.
    pub fn apply_transformations(
        &self,
        lazy_frame: LazyFrame,
        transformations: &[Transformation],
    ) -> Result<LazyFrame, ExecutorError> {
        self.apply_transformations_with_semantics(
            lazy_frame,
            transformations,
            &BuiltinTransformationSemantics::new(),
        )
    }

    /// Apply a list of transformations to a lazy frame using an explicit semantics provider.
    pub fn apply_transformations_with_semantics<S>(
        &self,
        mut lazy_frame: LazyFrame,
        transformations: &[Transformation],
        semantics: &S,
    ) -> Result<LazyFrame, ExecutorError>
    where
        S: TransformationSemantics,
    {
        if transformations
            .iter()
            .filter(|transformation| transformation.enabled)
            .map(|transformation| transformation.index)
            .is_sorted()
        {
            for transformation in transformations
                .iter()
                .filter(|transformation| transformation.enabled)
            {
                lazy_frame = self.apply_single_transformation_with_semantics(
                    lazy_frame,
                    transformation,
                    semantics,
                )?;
            }
        } else {
            let mut ordered: Vec<_> = transformations
                .iter()
                .filter(|transformation| transformation.enabled)
                .collect();
            ordered.sort_by_key(|transformation| transformation.index);
            for transformation in ordered {
                lazy_frame = self.apply_single_transformation_with_semantics(
                    lazy_frame,
                    transformation,
                    semantics,
                )?;
            }
        }

        Ok(lazy_frame)
    }

    /// Apply a single transformation to a lazy frame.
    ///
    /// This method leverages the main transformation registry to get the
    /// expression for each transformation, ensuring feature parity with
    /// the standard execution mode.
    fn apply_single_transformation_with_semantics<S>(
        &self,
        lazy_frame: LazyFrame,
        transformation: &Transformation,
        semantics: &S,
    ) -> Result<LazyFrame, ExecutorError>
    where
        S: TransformationSemantics,
    {
        // Check if transformation is streaming-compatible
        let compatibility = semantics.streaming_compatibility(&transformation.type_name);
        if let Some(reason) = compatibility.reason() {
            return Err(ExecutorError::Configuration(format!(
                "Transformation '{}' requires full dataset and cannot be used in streaming mode: {}. \
                 Consider using standard execution mode for pipelines with this transformation.",
                transformation.type_name, reason
            )));
        }

        // Handle Filter transformation specially (it's a row operation, not column transform)
        if transformation.type_name == TransformationType::Filter {
            return self.apply_filter(lazy_frame, transformation);
        }

        // Apply WHERE clause filter if present (conditional transformation)
        let lazy_frame = if let Some(where_clause) = &transformation.where_clause {
            if !where_clause.trim().is_empty() {
                self.apply_conditional_transformation(lazy_frame, transformation, where_clause)?
            } else {
                self.apply_column_transformation(lazy_frame, transformation)?
            }
        } else {
            self.apply_column_transformation(lazy_frame, transformation)?
        };

        Ok(lazy_frame)
    }

    /// Apply a column transformation using the main registry
    fn apply_column_transformation(
        &self,
        lazy_frame: LazyFrame,
        transformation: &Transformation,
    ) -> Result<LazyFrame, ExecutorError> {
        // Get the transformation expression from the main registry
        let expr =
            crate::transformation_bridge::execute_transformation_expr_in_shell(transformation)
                .map_err(|e| ExecutorError::TransformationFailed(e.to_string()))?;

        // Apply the declared output column, including ComputedColumn's parameter
        let result = lazy_frame.with_columns([expr.alias(transformation.get_output_column_name())]);

        Ok(result)
    }

    /// Apply a conditional transformation (with WHERE clause)
    ///
    /// This applies the transformation only to rows matching the WHERE clause,
    /// preserving other rows unchanged.
    fn apply_conditional_transformation(
        &self,
        lazy_frame: LazyFrame,
        transformation: &Transformation,
        where_clause: &str,
    ) -> Result<LazyFrame, ExecutorError> {
        // Parse the WHERE clause into a filter expression
        let adapter = WhereClauseAdapter::new();
        let condition_expr = adapter.parse_where_clause(where_clause).map_err(|e| {
            ExecutorError::ValidationFailed(format!("Failed to parse WHERE clause: {e}"))
        })?;

        // Get the transformation expression from the main registry
        let transform_expr =
            crate::transformation_bridge::execute_transformation_expr_in_shell(transformation)
                .map_err(|e| ExecutorError::TransformationFailed(e.to_string()))?;

        // Build conditional expression: when(condition).then(transform).otherwise(original)
        let column = &transformation.column;
        let conditional_expr = when(condition_expr)
            .then(transform_expr)
            .otherwise(col(column));

        let output_column = transformation.get_output_column_name();

        Ok(lazy_frame.with_columns([conditional_expr.alias(&output_column)]))
    }

    /// Apply filter transformation (row-level operation)
    fn apply_filter(
        &self,
        lazy_frame: LazyFrame,
        transformation: &Transformation,
    ) -> Result<LazyFrame, ExecutorError> {
        // First check where_clause on the transformation itself
        if let Some(where_clause) = &transformation.where_clause {
            if !where_clause.trim().is_empty() {
                let adapter = WhereClauseAdapter::new();
                let expr = adapter.parse_where_clause(where_clause).map_err(|e| {
                    ExecutorError::ValidationFailed(format!("Failed to parse WHERE clause: {e}"))
                })?;
                return Ok(lazy_frame.filter(expr));
            }
        }

        // Fall back to params.condition
        let condition = transformation
            .params
            .as_ref()
            .and_then(|p| p.get("condition"))
            .ok_or_else(|| {
                ExecutorError::Configuration(
                    "Filter requires 'where_clause' field or 'condition' parameter".to_string(),
                )
            })?;

        let adapter = WhereClauseAdapter::new();
        let expr = adapter.parse_where_clause(condition).map_err(|e| {
            ExecutorError::ValidationFailed(format!("Failed to parse filter condition: {e}"))
        })?;

        Ok(lazy_frame.filter(expr))
    }
}

#[cfg(test)]
mod tests {
    use super::StreamingTransformationExecutor;
    use crate::transformation_semantics::BuiltinTransformationSemantics;
    use seaglass_types::parsed::TransformationType;

    #[test]
    fn semantic_streaming_check_accepts_row_local_transformations() {
        assert!(StreamingTransformationExecutor::is_streaming_compatible(
            "UpperCase"
        ));
    }

    #[test]
    fn semantic_streaming_check_rejects_full_dataset_transformations() {
        assert!(!StreamingTransformationExecutor::is_streaming_compatible(
            "Sort"
        ));
        assert!(!StreamingTransformationExecutor::is_streaming_compatible(
            "Aggregate"
        ));
    }

    #[test]
    fn injected_builtin_streaming_checks_match_default_wrapper() {
        let semantics = BuiltinTransformationSemantics::new();
        let type_names = ["UpperCase", "Add", "Filter", "Aggregate", "SqlQuery"];

        for type_name in type_names {
            assert_eq!(
                StreamingTransformationExecutor::is_streaming_compatible(type_name),
                StreamingTransformationExecutor::is_streaming_compatible_with_semantics(
                    type_name, &semantics,
                )
            );
        }
    }

    #[test]
    fn injected_streaming_provider_can_reject_otherwise_compatible_transform() {
        let semantics =
            crate::transformation_semantics::test_support::RejectingTransformationSemantics::new(
                TransformationType::UpperCase,
            );

        assert!(StreamingTransformationExecutor::is_streaming_compatible(
            "UpperCase"
        ));
        assert!(
            !StreamingTransformationExecutor::is_streaming_compatible_with_semantics(
                "UpperCase",
                &semantics,
            )
        );
    }

    #[test]
    fn streaming_applies_enabled_numeric_transforms_by_stable_index(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::schema::Transformation;
        use polars::prelude::*;

        let transform = |name: &str, value: &str, index: u32, enabled: bool| {
            let mut transform = Transformation::new(name, "quantity", name);
            transform.params = Some(std::collections::HashMap::from([(
                "value".to_string(),
                value.to_string(),
            )]));
            transform.index = index;
            transform.enabled = enabled;
            transform
        };
        let cases = [
            (
                "unsorted",
                [
                    transform("Add", "10", 10, true),
                    transform("Multiply", "2", 0, true),
                    transform("Add", "3", 0, true),
                    transform("Multiply", "4", 10, true),
                    transform("Add", "1000", 0, false),
                ],
            ),
            (
                "sorted with disabled transform between equal indices",
                [
                    transform("Multiply", "2", 0, true),
                    transform("Add", "3", 0, true),
                    transform("Add", "10", 10, true),
                    transform("Add", "1000", 0, false),
                    transform("Multiply", "4", 10, true),
                ],
            ),
        ];
        let executor = StreamingTransformationExecutor::new();
        for (case, transformations) in cases {
            let input = df!["quantity" => &[1_i64]]?;
            let output = executor
                .apply_transformations(input.lazy(), &transformations)?
                .collect()?;
            let observed = output
                .column("quantity")?
                .get(0)?
                .to_string()
                .parse::<f64>()?;
            assert_eq!(observed, 60.0, "{case}");
        }
        Ok(())
    }
}
