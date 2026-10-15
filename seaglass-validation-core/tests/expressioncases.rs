#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

struct EmptyTable;

impl seaglass_validation_core::validation::ValidationTable for EmptyTable {
    fn row_count(
        &self,
    ) -> Result<u64, seaglass_validation_core::advanced::AdvancedValidationError> {
        Ok(0)
    }

    fn has_column(
        &self,
        _column_name: &str,
    ) -> Result<bool, seaglass_validation_core::advanced::AdvancedValidationError> {
        Ok(false)
    }

    fn null_count(
        &self,
        column_name: &str,
    ) -> Result<u64, seaglass_validation_core::advanced::AdvancedValidationError> {
        Err(
            seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(format!(
                "Column {column_name} not found"
            )),
        )
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn aggregate(
        &self,
        column_name: &str,
        _aggregate: seaglass_validation_core::validation::ValidationAggregate,
    ) -> Result<
        seaglass_validation_core::advanced::ValidationValue,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        Err(
            seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(format!(
                "Column {column_name} not found"
            )),
        )
    }
}

#[test]
fn literal_expression_needs_no_backend_data() {
    let result = seaglass_validation_core::advanced::ExpressionEvaluator::evaluate_with_table(
        &seaglass_validation_core::advanced::ValidationExpression::Literal(
            seaglass_validation_core::advanced::ValidationValue::Boolean(true),
        ),
        &EmptyTable,
        &std::collections::HashMap::new(),
    );

    assert!(matches!(
        result,
        Ok(seaglass_validation_core::advanced::ValidationValue::Boolean(true))
    ));
}

#[test]
fn missing_column_fails_with_structured_data_access_error() {
    let result = seaglass_validation_core::advanced::ExpressionEvaluator::evaluate_with_table(
        &seaglass_validation_core::advanced::ValidationExpression::Function {
            name: "sum".to_string(),
            args: vec![
                seaglass_validation_core::advanced::ValidationExpression::Column(
                    "missing".to_string(),
                ),
            ],
        },
        &EmptyTable,
        &std::collections::HashMap::new(),
    );

    assert!(matches!(
        result,
        Err(seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(_))
    ));
}
