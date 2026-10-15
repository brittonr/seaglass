//! Concrete dataframe entrypoint for validation expressions.

pub use seaglass_validation_core::advanced::expression_evaluator::MAX_VALIDATION_EXPRESSION_DEPTH;

/// Polars expression adapter.
pub struct ExpressionEvaluator;

impl ExpressionEvaluator {
    pub fn evaluate(
        expression: &seaglass_validation_core::advanced::ValidationExpression,
        dataframe: &polars::prelude::DataFrame,
        context: &std::collections::HashMap<
            String,
            seaglass_validation_core::advanced::ValidationValue,
        >,
    ) -> Result<
        seaglass_validation_core::advanced::ValidationValue,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        let table = crate::tabular::PolarsValidationTable::new(dataframe);
        seaglass_validation_core::advanced::ExpressionEvaluator::evaluate_with_table(
            expression, &table, context,
        )
    }
}
