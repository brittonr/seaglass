impl ExpressionEvaluator {
    /// Extract column name from first argument, validating args
    fn extract_column_arg<'a>(
        args: &'a [super::validation_types::ValidationExpression],
        function_name: &str,
    ) -> Result<&'a str, super::validation_types::AdvancedValidationError> {
        if args.is_empty() {
            return Err(
                super::validation_types::AdvancedValidationError::RuleExecution(format!(
                    "{function_name}() requires a column name"
                )),
            );
        }

        match &args[0] {
            super::validation_types::ValidationExpression::Column(col_name) => {
                Ok(col_name.as_str())
            }
            _ => Err(
                super::validation_types::AdvancedValidationError::RuleExecution(format!(
                    "{function_name}() argument must be a column name"
                )),
            ),
        }
    }

    /// Get a column from polars::prelude::DataFrame with error handling
    fn get_column<'a>(
        dataframe: &'a polars::prelude::DataFrame,
        column_name: &str,
    ) -> Result<&'a polars::prelude::Series, super::validation_types::AdvancedValidationError> {
        let column = dataframe.column(column_name).map_err(|_| {
            super::validation_types::AdvancedValidationError::DataAccess(format!(
                "Column {column_name} not found"
            ))
        })?;
        Ok(column.as_materialized_series())
    }

    /// Evaluate sum() function
    fn evaluate_sum(
        args: &[super::validation_types::ValidationExpression],
        dataframe: &polars::prelude::DataFrame,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        let column_name = Self::extract_column_arg(args, "sum")?;
        let series = Self::get_column(dataframe, column_name)?;

        series
            .sum::<f64>()
            .map(super::validation_types::ValidationValue::Float)
            .map_err(|_| {
                super::validation_types::AdvancedValidationError::RuleExecution(
                    "Cannot compute sum for non-numeric column".to_string(),
                )
            })
    }

    /// Evaluate avg()/mean() function
    fn evaluate_mean(
        args: &[super::validation_types::ValidationExpression],
        dataframe: &polars::prelude::DataFrame,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        let column_name = Self::extract_column_arg(args, "avg")?;
        let series = Self::get_column(dataframe, column_name)?;

        series
            .mean()
            .map(super::validation_types::ValidationValue::Float)
            .ok_or_else(|| {
                super::validation_types::AdvancedValidationError::RuleExecution(
                    "Cannot compute mean for non-numeric column".to_string(),
                )
            })
    }

    /// Evaluate max() function
    fn evaluate_max(
        args: &[super::validation_types::ValidationExpression],
        dataframe: &polars::prelude::DataFrame,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        let column_name = Self::extract_column_arg(args, "max")?;
        let series = Self::get_column(dataframe, column_name)?;

        Self::compute_numeric_extremum(series, true)
    }

    /// Evaluate min() function
    fn evaluate_min(
        args: &[super::validation_types::ValidationExpression],
        dataframe: &polars::prelude::DataFrame,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        let column_name = Self::extract_column_arg(args, "min")?;
        let series = Self::get_column(dataframe, column_name)?;

        Self::compute_numeric_extremum(series, false)
    }

    /// Compute min or max value from a series based on data type
    fn compute_numeric_extremum(
        series: &polars::prelude::Series,
        is_max: bool,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        let operation_name = if is_max { "max" } else { "min" };

        match series.dtype() {
            polars::prelude::DataType::Float32 | polars::prelude::DataType::Float64 => {
                let float_series = series.f64().map_err(|_| {
                    super::validation_types::AdvancedValidationError::RuleExecution(
                        "Failed to cast to float".to_string(),
                    )
                })?;

                let value = if is_max {
                    float_series.max()
                } else {
                    float_series.min()
                };

                value
                    .map(super::validation_types::ValidationValue::Float)
                    .ok_or_else(|| {
                        super::validation_types::AdvancedValidationError::RuleExecution(format!(
                            "No {operation_name} value found"
                        ))
                    })
            }
            polars::prelude::DataType::Int32 | polars::prelude::DataType::Int64 => {
                let int_series = series.i64().map_err(|_| {
                    super::validation_types::AdvancedValidationError::RuleExecution(
                        "Failed to cast to integer".to_string(),
                    )
                })?;

                let value = if is_max {
                    int_series.max()
                } else {
                    int_series.min()
                };

                value
                    .map(super::validation_types::ValidationValue::Integer)
                    .ok_or_else(|| {
                        super::validation_types::AdvancedValidationError::RuleExecution(format!(
                            "No {operation_name} value found"
                        ))
                    })
            }
            _ => Err(
                super::validation_types::AdvancedValidationError::RuleExecution(format!(
                    "Unsupported data type for {operation_name}"
                )),
            ),
        }
    }

    /// Evaluate is_not_null() function
    fn evaluate_is_not_null(
        args: &[super::validation_types::ValidationExpression],
        dataframe: &polars::prelude::DataFrame,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        let column_name = Self::extract_column_arg(args, "is_not_null")?;
        let series = Self::get_column(dataframe, column_name)?;

        Ok(super::validation_types::ValidationValue::Boolean(
            series.null_count() == 0,
        ))
    }

    /// Evaluate null_rate() function
    fn evaluate_null_rate(
        args: &[super::validation_types::ValidationExpression],
        dataframe: &polars::prelude::DataFrame,
    ) -> Result<
        super::validation_types::ValidationValue,
        super::validation_types::AdvancedValidationError,
    > {
        let column_name = Self::extract_column_arg(args, "null_rate")?;
        let series = Self::get_column(dataframe, column_name)?;

        let null_count = series.null_count() as f64;
        let total_count = series.len() as f64;
        let rate = if total_count > 0.0 {
            null_count / total_count
        } else {
            0.0
        };

        Ok(super::validation_types::ValidationValue::Float(rate))
    }
}
